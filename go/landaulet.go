// Package landaulet provides a zero-dependency Go driver speaking the landaulet protocol
// (`describe`, `run`, `count`, and `batch`).
package landaulet

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"os"
	"runtime"
	"runtime/debug"
	"strings"
)

var blackBoxSink any

// BlackBox prevents the compiler from optimizing away a value produced by a measured function.
func BlackBox[T any](value T) {
	blackBoxSink = value
}

//go:noinline
func landauletBatchBoundary() {
	runtime.KeepAlive(blackBoxSink)
}

// Sizes holds input sizes keyed by variable name (e.g. "n").
type Sizes map[string]float64

// Get returns the named size or panics if missing.
func (s Sizes) Get(name string) float64 {
	v, ok := s[name]
	if !ok {
		panic("landaulet: missing size: " + name)
	}
	return v
}

// Count returns the named size rounded to an integer count.
func (s Sizes) Count(name string) int {
	return int(math.Round(s.Get(name)))
}

// Points is a sequence of input sizes to measure at.
type Points []Sizes

// Doubling returns points where name doubles from `from` up to `to`.
func Doubling(name string, from, to int) Points {
	var out Points
	for n := from; n <= to; n *= 2 {
		out = append(out, Sizes{name: float64(n)})
		if n > to/2 {
			break
		}
	}
	return out
}

// At returns points at explicit values of name.
func At(name string, values ...float64) Points {
	out := make(Points, 0, len(values))
	for _, v := range values {
		out = append(out, Sizes{name: v})
	}
	return out
}

// Product returns the Cartesian product of two point sets.
func Product(a, b Points) Points {
	out := make(Points, 0, len(a)*len(b))
	for _, left := range a {
		for _, right := range b {
			merged := make(Sizes, len(left)+len(right))
			for k, v := range left {
				merged[k] = v
			}
			for k, v := range right {
				merged[k] = v
			}
			out = append(out, merged)
		}
	}
	return out
}

// Declared describes a function's name, cost declaration, and optional named constants.
type Declared struct {
	Name      string
	Cost      string
	Constants map[string]float64
}

// RowSpec configures amortized `in_a_row` measurement.
type RowSpec struct {
	Size  string `json:"size"`
	Calls uint32 `json:"calls"`
}

// Entry is a registered benchmark held by Suite.
type Entry interface {
	describe() describedFunction
	run(which, part string, rounds uint32, sizes Sizes, marked bool)
}

// Bench builds a benchmark entry for state type S.
type Bench[S any] struct {
	declared    Declared
	points      Points
	worstPoints Points
	rounds      uint32
	row         *RowSpec
	build       func(Sizes) S
	worstBuild  func(Sizes) S
	empty       func() S
	fresh       func(*S)
}

// NewBench creates a benchmark for declared with average input points and builder.
func NewBench[S any](declared Declared, points Points, build func(Sizes) S) *Bench[S] {
	return &Bench[S]{
		declared: declared,
		points:   points,
		rounds:   128,
		build:    build,
	}
}

// Rounds sets the base round count.
func (b *Bench[S]) Rounds(count uint32) *Bench[S] {
	b.rounds = count
	return b
}

// Fresh sets a callback invoked before each round (whose cost is subtracted).
func (b *Bench[S]) Fresh(fn func(*S)) *Bench[S] {
	b.fresh = fn
	return b
}

// Worst configures worst-case input points and builder.
func (b *Bench[S]) Worst(points Points, build func(Sizes) S) *Bench[S] {
	b.worstPoints = points
	b.worstBuild = build
	return b
}

// InARow configures amortized calls-in-a-row measurement starting from an empty state.
func (b *Bench[S]) InARow(size string, calls uint32, empty func() S) *Bench[S] {
	b.row = &RowSpec{Size: size, Calls: calls}
	b.empty = empty
	return b
}

// Run finishes building the benchmark with the measured work callback.
func (b *Bench[S]) Run(work func(*S)) Entry {
	return &task[S]{bench: *b, work: work}
}

type task[S any] struct {
	bench Bench[S]
	work  func(*S)
}

func (t *task[S]) describe() describedFunction {
	return describedFunction{
		Name:        t.bench.declared.Name,
		Cost:        t.bench.declared.Cost,
		Constants:   t.bench.declared.Constants,
		Rounds:      t.bench.rounds,
		Points:      t.bench.points,
		WorstPoints: t.bench.worstPoints,
		Row:         t.bench.row,
	}
}

func (t *task[S]) makeState(which string, sizes Sizes) S {
	if which == "worst" && t.bench.worstBuild != nil {
		return t.bench.worstBuild(sizes)
	}
	if which == "amortized" && t.bench.empty != nil {
		return t.bench.empty()
	}
	return t.bench.build(sizes)
}

func (t *task[S]) run(which, part string, rounds uint32, sizes Sizes, marked bool) {
	runtime.GOMAXPROCS(1)
	prevGC := debug.SetGCPercent(-1)
	defer debug.SetGCPercent(prevGC)

	state := t.makeState(which, sizes)
	if marked {
		landauletBatchBoundary()
	}
	for i := uint32(0); i < rounds; i++ {
		if t.bench.fresh != nil {
			t.bench.fresh(&state)
		}
		forgetStates()
		if part == "work" {
			t.work(&state)
		}
	}
	if marked {
		landauletBatchBoundary()
	}
}

type describedFunction struct {
	Name        string             `json:"name"`
	Cost        string             `json:"cost"`
	Constants   map[string]float64 `json:"constants,omitempty"`
	Rounds      uint32             `json:"rounds"`
	Points      Points             `json:"points"`
	WorstPoints Points             `json:"worst_points,omitempty"`
	Row         *RowSpec           `json:"row,omitempty"`
}

type description struct {
	Language    string              `json:"language"`
	Functions   []describedFunction `json:"functions"`
	BatchMarker string              `json:"batch_marker,omitempty"`
	Counter     string              `json:"counter,omitempty"`
}

// Suite holds benchmarks and answers `describe`, `run`, `count`, and `batch`.
type Suite struct {
	entries []Entry
}

// With registers one benchmark entry on the suite.
func (s *Suite) With(entry Entry) *Suite {
	s.entries = append(s.entries, entry)
	return s
}

func (s *Suite) find(name string) (Entry, error) {
	for _, entry := range s.entries {
		if entry.describe().Name == name {
			return entry, nil
		}
	}
	return nil, fmt.Errorf("unknown function: %s", name)
}

func (s *Suite) writeDescribe(out io.Writer) error {
	fns := make([]describedFunction, 0, len(s.entries))
	for _, entry := range s.entries {
		fns = append(fns, entry.describe())
	}
	desc := description{
		Language:    "go",
		Functions:   fns,
		BatchMarker: "*landauletBatchBoundary*",
		Counter:     "driver",
	}
	data, err := json.Marshal(desc)
	if err != nil {
		return err
	}
	_, err = out.Write(append(data, '\n'))
	return err
}

func (s *Suite) runOne(args []string) error {
	req, err := parseRunArgs(args)
	if err != nil {
		return err
	}
	entry, err := s.find(req.name)
	if err != nil {
		return err
	}
	entry.run(req.which, req.part, req.rounds, req.sizes, false)
	return nil
}

func (s *Suite) countOne(args []string, out io.Writer) error {
	req, err := parseRunArgs(args)
	if err != nil {
		return err
	}
	entry, err := s.find(req.name)
	if err != nil {
		return err
	}
	recorded := collectMetrics(func() {
		entry.run(req.which, req.part, req.rounds, req.sizes, false)
	})
	var defaultInstructions uint64
	if req.part == "work" {
		defaultInstructions = uint64(req.rounds)
	}
	return writeCountedJSON(out, defaultInstructions, recorded)
}

type batchItem struct {
	entry Entry
	req   runRequest
}

func (s *Suite) readBatch(in io.Reader) ([]batchItem, error) {
	var plan []batchItem
	scanner := bufio.NewScanner(in)
	for scanner.Scan() {
		line := strings.TrimSpace(scanner.Text())
		if line == "" {
			continue
		}
		req, err := parseBatchLine(line)
		if err != nil {
			return nil, err
		}
		entry, err := s.find(req.name)
		if err != nil {
			return nil, err
		}
		plan = append(plan, batchItem{entry: entry, req: req})
	}
	return plan, scanner.Err()
}

func (s *Suite) runBatch(in io.Reader) error {
	plan, err := s.readBatch(in)
	if err != nil {
		return err
	}
	for _, item := range plan {
		item.entry.run(item.req.which, item.req.part, item.req.rounds, item.req.sizes, true)
	}
	return nil
}

// Answer executes a single driver command against out and in.
func (s *Suite) Answer(args []string, out io.Writer, in io.Reader) error {
	if len(args) == 0 {
		return errors.New("usage: describe | run ... | count ... | batch")
	}
	var err error
	switch args[0] {
	case "describe":
		err = s.writeDescribe(out)
	case "run":
		err = s.runOne(args[1:])
	case "count":
		err = s.countOne(args[1:], out)
	case "batch":
		err = s.runBatch(in)
	default:
		err = fmt.Errorf("unknown command: %s", args[0])
	}
	return err
}

// Main runs the driver against os.Args, os.Stdout, and os.Stdin.
func (s *Suite) Main() {
	if err := s.Answer(os.Args[1:], os.Stdout, os.Stdin); err != nil {
		fmt.Fprintf(os.Stderr, "landaulet: %v\n", err)
		os.Exit(1)
	}
}
