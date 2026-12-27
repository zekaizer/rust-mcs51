/* The functions that the tests of compiler-rt call by name, as the operations for which our compiler calls its runtime
   library. The library cannot be called by these names: it has a calling convention of its own.
   The tests also want results where the operation of C has none: overflow wraps, and a float that does not fit becomes
   the nearest integer. */
typedef long si;
typedef unsigned long su;
typedef long long di;
typedef unsigned long long du;
typedef __int128 ti;
typedef unsigned __int128 tu;

#define SHIFTS(s, u, w) \
    s __ashl##w##3(s a, int b) { return a << b; } \
    s __ashr##w##3(s a, int b) { return a >> b; } \
    s __lshr##w##3(s a, int b) { return (u)a >> b; }
#define ARITHMETIC(s, u, w) \
    s __mul##w##3(s a, s b) { return (u)a * b; } \
    s __div##w##3(s a, s b) { return b == -1 ? (s)-(u)a : a / b; } \
    s __mod##w##3(s a, s b) { return b == -1 ? 0 : a % b; } \
    u __udiv##w##3(u a, u b) { return a / b; } \
    u __umod##w##3(u a, u b) { return a % b; } \
    s __divmod##w##4(s a, s b, s *rest) { *rest = __mod##w##3(a, b); return __div##w##3(a, b); } \
    u __udivmod##w##4(u a, u b, u *rest) { *rest = a % b; return a / b; } \
    s __mulo##w##4(s a, s b, int *over) { s r; *over = __builtin_mul_overflow(a, b, &r); return r; }
SHIFTS(si, su, si) SHIFTS(di, du, di) SHIFTS(ti, tu, ti)
ARITHMETIC(si, su, si) ARITHMETIC(di, du, di) ARITHMETIC(ti, tu, ti)

float __addsf3(float a, float b) { return a + b; }
float __subsf3(float a, float b) { return a - b; }
float __mulsf3(float a, float b) { return a * b; }
float __divsf3(float a, float b) { return a / b; }
float __powisf2(float a, int n) { return __builtin_powif(a, n); }

/* -1, 0, 1 for less, equal, greater. Not ordered is 1, and -1 where the caller asks for "greater". */
int __eqsf2(float a, float b) { return a == b ? 0 : a < b ? -1 : 1; }
int __nesf2(float a, float b) { return a != b ? a < b ? -1 : 1 : 0; }
int __ltsf2(float a, float b) { return a < b ? -1 : a == b ? 0 : 1; }
int __lesf2(float a, float b) { return a <= b ? a == b ? 0 : -1 : 1; }
int __cmpsf2(float a, float b) { return a < b ? -1 : a == b ? 0 : 1; }
int __gtsf2(float a, float b) { return a > b ? 1 : a == b ? 0 : -1; }
int __gesf2(float a, float b) { return a >= b ? a == b ? 0 : 1 : -1; }
int __unordsf2(float a, float b) { return __builtin_isunordered(a, b); }

float __floatsisf(si a) { return a; }
float __floatunsisf(su a) { return a; }
float __floatdisf(di a) { return a; }
float __floatundisf(du a) { return a; }
#define LIMIT(s, u) ((u)1 << (8 * sizeof(s) - 1))
si __fixsfsi(float a) { return a >= LIMIT(si, su) ? LIMIT(si, su) - 1 : a >= -(float)LIMIT(si, su) ? (si)a : LIMIT(si, su); }
di __fixsfdi(float a) { return a >= LIMIT(di, du) ? LIMIT(di, du) - 1 : a >= -(float)LIMIT(di, du) ? (di)a : LIMIT(di, du); }
su __fixunssfsi(float a) { return a >= 2.0f * LIMIT(si, su) ? -1 : a > 0 ? (su)a : 0; }
du __fixunssfdi(float a) { return a >= 2.0f * LIMIT(di, du) ? -1 : a > 0 ? (du)a : 0; }
