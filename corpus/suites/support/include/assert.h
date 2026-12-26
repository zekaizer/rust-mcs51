#undef assert
_Noreturn void abort(void);
#define assert(c) ((c) ? (void)0 : abort())
