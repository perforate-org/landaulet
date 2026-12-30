package landaulet

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"strconv"
	"strings"
)

type countedPayload struct {
	Instructions uint64            `json:"instructions"`
	Metrics      map[string]uint64 `json:"metrics,omitempty"`
}

func writeCountedJSON(out io.Writer, defaultInstructions uint64, recorded map[string]uint64) error {
	instructions := defaultInstructions
	if v, ok := recorded["instructions"]; ok {
		instructions = v
		delete(recorded, "instructions")
	}
	payload := countedPayload{Instructions: instructions}
	if len(recorded) > 0 {
		payload.Metrics = recorded
	}
	data, err := json.Marshal(payload)
	if err != nil {
		return err
	}
	_, err = out.Write(append(data, '\n'))
	return err
}

type runRequest struct {
	name   string
	which  string
	part   string
	rounds uint32
	sizes  Sizes
}

func parseSizes(tokens []string) (Sizes, error) {
	sizes := make(Sizes, len(tokens))
	for _, token := range tokens {
		k, v, ok := strings.Cut(token, "=")
		if !ok || k == "" || v == "" {
			return nil, fmt.Errorf("bad size argument: %s", token)
		}
		parsed, err := strconv.ParseFloat(v, 64)
		if err != nil {
			return nil, fmt.Errorf("bad size value %q: %w", token, err)
		}
		sizes[k] = parsed
	}
	return sizes, nil
}

func isValidCase(which string) bool {
	return which == "average" || which == "worst" || which == "amortized"
}

func isValidPart(part string) bool {
	return part == "fresh" || part == "work"
}

func parseRunArgs(args []string) (runRequest, error) {
	if len(args) < 4 {
		return runRequest{}, errors.New("run requires: <function> <case> <part> <rounds> [sizes...]")
	}
	which, part := args[1], args[2]
	if !isValidCase(which) || !isValidPart(part) {
		return runRequest{}, fmt.Errorf("unknown case or part: %s %s", which, part)
	}
	rounds, err := strconv.ParseUint(args[3], 10, 32)
	if err != nil {
		return runRequest{}, fmt.Errorf("bad rounds %q: %w", args[3], err)
	}
	sizes, err := parseSizes(args[4:])
	if err != nil {
		return runRequest{}, err
	}
	return runRequest{name: args[0], which: which, part: part, rounds: uint32(rounds), sizes: sizes}, nil
}

func parseBatchLine(line string) (runRequest, error) {
	var tokens []string
	if err := json.Unmarshal([]byte(line), &tokens); err != nil {
		return runRequest{}, fmt.Errorf("bad batch line: %w", err)
	}
	if len(tokens) == 0 || tokens[0] != "run" {
		return runRequest{}, errors.New("batch line must start with \"run\"")
	}
	return parseRunArgs(tokens[1:])
}
