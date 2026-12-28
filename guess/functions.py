"""Functions whose problem is known, under names that do not give it away.

Most solve it slowly, as those do that landaulet has something to say about. The comment above each
is the problem in ``crates/cli/advice/problems.json``, or ``nothing`` where none of them fits.
``check.py`` reads this file as text: nothing here is run.
"""
# ruff: noqa


# two_sum
def f(xs, t):
    for i in range(len(xs)):
        for j in range(i + 1, len(xs)):
            if xs[i] + xs[j] == t:
                return i, j
    return None


# has_duplicate
def f(xs):
    for i in range(len(xs)):
        for j in range(i):
            if xs[i] == xs[j]:
                return True
    return False


# inversions
def f(xs):
    c = 0
    for i in range(len(xs)):
        for j in range(i + 1, len(xs)):
            if xs[i] > xs[j]:
                c += 1
    return c


# max_subarray
def f(xs):
    best = xs[0]
    for i in range(len(xs)):
        s = 0
        for x in xs[i:]:
            s += x
            best = max(best, s)
    return best


# range_sum
def f(xs, qs):
    out = []
    for a, b in qs:
        s = 0
        for i in range(a, b):
            s += xs[i]
        out.append(s)
    return out


# range_min
def f(xs, qs):
    out = []
    for a, b in qs:
        out.append(min(xs[a:b]))
    return out


# range_add
def f(n, us):
    v = [0] * n
    for a, b, d in us:
        for i in range(a, b):
            v[i] += d
    return v


# range_distinct
def f(xs, qs):
    return [len(set(xs[a:b])) for a, b in qs]


# sliding_window_min
def f(xs, k):
    return [max(xs[i : i + k]) for i in range(len(xs) - k + 1)]


# next_greater
def f(xs):
    r = [-1] * len(xs)
    for i in range(len(xs)):
        for j in range(i + 1, len(xs)):
            if xs[j] > xs[i]:
                r[i] = j
                break
    return r


# largest_rectangle
def f(h):
    best = 0
    for i in range(len(h)):
        low = h[i]
        for j in range(i, len(h)):
            low = min(low, h[j])
            best = max(best, low * (j - i + 1))
    return best


# longest_increasing_subsequence
def f(xs):
    d = [1] * len(xs)
    for i in range(len(xs)):
        for j in range(i):
            if xs[j] < xs[i]:
                d[i] = max(d[i], d[j] + 1)
    return max(d, default=0)


# mode
def f(xs):
    best, most = None, 0
    for x in xs:
        c = 0
        for y in xs:
            if x == y:
                c += 1
        if c > most:
            best, most = x, c
    return best


# mex
def f(xs):
    i = 0
    while i in xs:
        i += 1
    return i


# intersection
def f(xs, ys):
    return [x for x in xs if x in ys]


# three_sum
def f(xs, t):
    n = len(xs)
    for i in range(n):
        for j in range(i + 1, n):
            for k in range(j + 1, n):
                if xs[i] + xs[j] + xs[k] == t:
                    return i, j, k
    return None


# subarray_with_sum
def f(xs, t):
    c = 0
    for i in range(len(xs)):
        s = 0
        for j in range(i, len(xs)):
            s += xs[j]
            if s == t:
                c += 1
    return c


# running_median
def f(xs):
    seen, out = [], []
    for x in xs:
        seen.append(x)
        seen.sort()
        out.append(seen[len(seen) // 2])
    return out


# max_overlap
def f(vs):
    best = 0
    for a, _ in vs:
        c = 0
        for s, e in vs:
            if s <= a < e:
                c += 1
        best = max(best, c)
    return best


# find_text
def f(a, b):
    for i in range(len(a) - len(b) + 1):
        j = 0
        while j < len(b) and a[i + j] == b[j]:
            j += 1
        if j == len(b):
            return i
    return -1


# longest_palindrome
def f(s):
    best = ""
    for i in range(len(s)):
        for a, b in ((i, i), (i, i + 1)):
            while a >= 0 and b < len(s) and s[a] == s[b]:
                a -= 1
                b += 1
            if b - a - 1 > len(best):
                best = s[a + 1 : b]
    return best


# suffix_array
def f(s):
    return sorted(range(len(s)), key=lambda i: s[i:])


# distinct_substrings
def f(s):
    seen = set()
    for i in range(len(s)):
        for j in range(i + 1, len(s) + 1):
            seen.add(s[i:j])
    return len(seen)


# smallest_rotation
def f(s):
    return min(range(len(s)), key=lambda i: s[i:] + s[:i])


# edit_distance
def f(a, b):
    if not a or not b:
        return len(a) + len(b)
    if a[0] == b[0]:
        return f(a[1:], b[1:])
    return 1 + min(f(a[1:], b), f(a, b[1:]), f(a[1:], b[1:]))


# longest_common_subsequence
def f(a, b):
    if not a or not b:
        return 0
    if a[-1] == b[-1]:
        return f(a[:-1], b[:-1]) + 1
    return max(f(a[:-1], b), f(a, b[:-1]))


# knapsack
def f(ws, vs, c, i=0):
    if i == len(ws):
        return 0
    best = f(ws, vs, c, i + 1)
    if ws[i] <= c:
        best = max(best, vs[i] + f(ws, vs, c - ws[i], i + 1))
    return best


# power
def f(a, k, m):
    r = 1
    for _ in range(k):
        r = r * a % m
    return r


# fibonacci
def f(n):
    a, b = 0, 1
    for _ in range(n):
        a, b = b, (a + b) % 1000000007
    return a


# is_prime
def f(n):
    if n < 2:
        return False
    for d in range(2, n):
        if n % d == 0:
            return False
    return True


# divisors
def f(n):
    return [d for d in range(1, n + 1) if n % d == 0]


# convolution
def f(a, b):
    r = [0] * (len(a) + len(b) - 1)
    for i, x in enumerate(a):
        for j, y in enumerate(b):
            r[i + j] += x * y
    return r


# discrete_logarithm
def f(a, b, m):
    x = 1 % m
    for k in range(m):
        if x == b:
            return k
        x = x * a % m
    return None


# shortest_path
def f(adj, s):
    d = {s: 0}
    done = set()
    while True:
        u = min((v for v in d if v not in done), key=d.get, default=None)
        if u is None:
            return d
        done.add(u)
        for v, w in adj[u]:
            if v not in d or d[u] + w < d[v]:
                d[v] = d[u] + w


# minimum_spanning_tree
def f(n, es):
    group = list(range(n))
    total = 0
    for w, a, b in sorted(es):
        if group[a] != group[b]:
            total += w
            old, new = group[a], group[b]
            group = [new if g == old else g for g in group]
    return total


# connected_components
def f(n, es):
    c = list(range(n))
    changed = True
    while changed:
        changed = False
        for a, b in es:
            low = min(c[a], c[b])
            if c[a] != low or c[b] != low:
                c[a] = c[b] = low
                changed = True
    return len(set(c))


# topological_sort
def f(nodes, deps):
    out = []
    left = set(nodes)
    while left:
        for n in sorted(left):
            if not any(a in left for a, b in deps if b == n):
                out.append(n)
                left.remove(n)
                break
        else:
            return None
    return out


# lowest_common_ancestor
def f(parent, qs):
    out = []
    for a, b in qs:
        up = set()
        while a != -1:
            up.add(a)
            a = parent[a]
        while b not in up:
            b = parent[b]
        out.append(b)
    return out


# tree_distances
def f(adj):
    out = []
    for s in range(len(adj)):
        total, stack = 0, [(s, -1, 0)]
        while stack:
            u, p, d = stack.pop()
            total += d
            stack.extend((v, u, d + 1) for v in adj[u] if v != p)
        out.append(total)
    return out


# closest_pair
def f(ps):
    best = float("inf")
    for i, (a, b) in enumerate(ps):
        for c, d in ps[:i]:
            best = min(best, (a - c) ** 2 + (b - d) ** 2)
    return best


# farthest_pair
def f(ps):
    best = 0
    for i, (a, b) in enumerate(ps):
        for c, d in ps[:i]:
            best = max(best, (a - c) ** 2 + (b - d) ** 2)
    return best


# convex_hull
def f(ps):
    out = []
    p = min(ps)
    while True:
        out.append(p)
        q = ps[0]
        for r in ps:
            cross = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
            if q == p or cross < 0:
                q = r
        p = q
        if p == out[0]:
            return out


# points_in_rectangles
def f(ps, rs):
    return [sum(a <= x <= b and c <= y <= d for x, y in ps) for a, b, c, d in rs]


# nothing
def f(ps, ms):
    out = []
    for i, (x, y) in enumerate(ps):
        ax = ay = 0.0
        for j, (u, v) in enumerate(ps):
            if i != j:
                dx, dy = u - x, v - y
                r = (dx * dx + dy * dy) ** 1.5
                ax += ms[j] * dx / r
                ay += ms[j] * dy / r
        out.append((ax, ay))
    return out


# nothing
def f(g):
    h, w = len(g), len(g[0])
    out = [[0] * w for _ in range(h)]
    for y in range(h):
        for x in range(w):
            c = sum(
                g[(y + a) % h][(x + b) % w] for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b
            )
            out[y][x] = int(c == 3 or (c == 2 and g[y][x]))
    return out


# nothing
def f(a, b):
    n = len(a)
    return [[a[i][j] + b[i][j] for j in range(n)] for i in range(n)]


# nothing
def f(users, orders):
    lines = []
    for user in users:
        lines.append(f"# {user.name}")
        for order in orders[user.id]:
            lines.append(f"- {order.date}: {order.total}")
    return "\n".join(lines)


# nothing
def f(m):
    return [list(row) for row in zip(*m)]


# nothing
def f(names):
    out = []
    for a in names:
        for b in names:
            if a != b:
                out.append(f"{a} vs {b}")
    return out


# nothing
def f(rows):
    out = ""
    for row in rows:
        out = out + ",".join(str(c) for c in row) + "\n"
    return out


# nothing
def f(xs):
    for i in range(len(xs)):
        for j in range(len(xs) - 1 - i):
            if xs[j] > xs[j + 1]:
                xs[j], xs[j + 1] = xs[j + 1], xs[j]
    return xs


# nothing
def f(img, k):
    h, w = len(img), len(img[0])
    r = len(k) // 2
    out = [[0.0] * w for _ in range(h)]
    for y in range(r, h - r):
        for x in range(r, w - r):
            for i, row in enumerate(k):
                for j, c in enumerate(row):
                    out[y][x] += c * img[y + i - r][x + j - r]
    return out


# nothing
def f(cache, key, load):
    if key in cache:
        cache.move_to_end(key)
        return cache[key]
    value = cache[key] = load(key)
    if len(cache) > 128:
        cache.popitem(last=False)
    return value


# nothing
def f(x, y, lr, steps):
    w = [0.0] * len(x[0])
    for _ in range(steps):
        for a, t in zip(x, y):
            e = sum(p * q for p, q in zip(w, a)) - t
            w = [p - lr * e * q for p, q in zip(w, a)]
    return w


# nothing
def f(text):
    out, i = [], 0
    while i < len(text):
        c = text[i]
        if c.isspace():
            i += 1
        elif c.isdigit():
            j = i
            while j < len(text) and text[j].isdigit():
                j += 1
            out.append(int(text[i:j]))
            i = j
        else:
            out.append(c)
            i += 1
    return out
