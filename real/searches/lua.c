/* Lua: `table.sort`, a quicksort by the median of three. */

#include "search.h"

#include "lauxlib.h"
#include "lua.h"
#include "lualib.h"

typedef struct {
    size_t n;
    int *given;
    lua_State *lua;
} state;

static void *build(const landaulet_sizes *sizes) {
    ints *numbers = (ints *)build_ints(sizes);
    state *of = (state *)malloc(sizeof(state));
    of->n = numbers->n;
    of->given = numbers->given;
    free(numbers->room);
    free(numbers);
    of->lua = luaL_newstate();
    luaL_openlibs(of->lua);
    return of;
}

static void drop(void *input) {
    state *of = (state *)input;
    lua_close(of->lua);
    free(of->given);
    free(of);
}

static void sort(void *input) {
    state *of = (state *)input;
    lua_State *lua = of->lua;
    lua_getglobal(lua, "table");
    lua_getfield(lua, -1, "sort");
    lua_createtable(lua, (int)of->n, 0);
    for (size_t at = 0; at < of->n; ++at) {
        lua_pushinteger(lua, of->given[at]);
        lua_rawseti(lua, -2, (int)at + 1);
    }
    lua_call(lua, 1, 0);
    lua_pop(lua, 1);
}

int main(int argc, char **argv) {
    const landaulet_bench benches[] = {
        search_bench("table.sort", "n * log(n)", build, sort, drop),
    };
    return ANSWER(benches);
}
