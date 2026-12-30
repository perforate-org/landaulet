//go:build !landaulet_ghost

package landaulet

// The nodes that the search is in, the innermost last: whether each led to a result yet. Under
// metricsMu.
var openNodes []bool

// Node says that a search got to a node, until what it returns is called: `defer landaulet.Node()()`
// first thing in the call of the recursion. Where there is a result, say Useful. All nodes of a
// search have to be in one goroutine.
//
// `landaulet measure --backend driver` sets how many nodes there are ("nodes") against how many led
// to a result ("live"), themselves or by a node within: only the others can be pruned.
func Node() (leave func()) {
	metricsMu.Lock()
	defer metricsMu.Unlock()
	if activeMetrics == nil {
		return func() {}
	}
	openNodes = append(openNodes, false)
	activeMetrics["nodes"]++
	// Told also if none does.
	activeMetrics["live"] += 0
	return leaveNode
}

// Useful says that the search found a result, as a solution or a better one than before, in the
// innermost Node.
func Useful() {
	metricsMu.Lock()
	markInnermost()
	metricsMu.Unlock()
}

func leaveNode() {
	metricsMu.Lock()
	defer metricsMu.Unlock()
	last := len(openNodes) - 1
	if activeMetrics == nil || last < 0 {
		return
	}
	isLive := openNodes[last]
	openNodes = openNodes[:last]
	if isLive {
		activeMetrics["live"]++
		markInnermost()
	}
}

func markInnermost() {
	if last := len(openNodes) - 1; last >= 0 {
		openNodes[last] = true
	}
}
