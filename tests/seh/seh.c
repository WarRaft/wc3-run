/* The guest's half of tests/seh.rs: a 32-bit DLL with exception frames
   written by hand, as MSVC's runtime has them (mingw's C++ has none).
   Built by build.sh; the DLL is kept, so the tests need no compiler. */

typedef unsigned u32;
#define API __declspec(dllexport)
#define WIN __declspec(dllimport) __attribute__((stdcall))

typedef struct { u32 code, flags; void *chained; u32 address, n, p[15]; } Rec;
typedef struct {
    u32 flags, dr[6], fpu[28], gs, fs, es, ds, edi, esi, ebx, edx, ecx, eax, ebp, eip, cs, eflags, esp, ss;
} Ctx;
/* A frame of try_call's. */
typedef struct Reg { struct Reg *next; void *handler; u32 user; u32 esp, ebp; } Reg;
typedef int Handler(Rec *, Reg *, Ctx *, void *);
typedef u32 Fn(u32);

WIN void RaiseException(u32, u32, u32, const u32 *);
WIN void RtlUnwind(void *, void *, Rec *, u32);
WIN void *SetUnhandledExceptionFilter(void *);
/* The test's own (win::provide). */
WIN u32 HostCall(Fn *, u32);   /* calls the guest back, a lock and a value held */
WIN void HostMark(void);       /* notes how deep the host's stack is */

/* What the handlers saw: user << 16 | the record's flags. */
API u32 noted[64], notes;
static void note(u32 v) { if (notes < 64) noted[notes++] = v; }

u32 try_call(Fn *, u32, Handler *, u32, u32 *);
void go_catch(Reg *, u32) __attribute__((noreturn));
/* (function, argument, handler, user, caught): the function called with a
   frame on the chain; or, caught, go_catch's value and *caught 1. */
__asm__(
    ".intel_syntax noprefix\n"
    "_try_call: push ebp; mov ebp, esp; push ebx; push esi; push edi\n"
    "push ebp; push 0; push [ebp+20]; push [ebp+16]; push fs:[0]\n"
    "mov [esp+12], esp; mov fs:[0], esp\n"
    "push [ebp+12]; call [ebp+8]; add esp, 4\n"
    "1: pop fs:[0]; add esp, 16; pop edi; pop esi; pop ebx; pop ebp; ret\n"
    "_go_catch: mov ecx, [esp+4]; mov eax, [esp+8]; mov esp, [ecx+12]; mov ebp, [ecx+16]\n"
    "mov fs:[0], ecx; mov ecx, [ebp+24]; mov dword ptr [ecx], 1; jmp 1b\n"
    ".att_syntax\n");

static int unwinding(Rec *r) { return r->flags & 6; }

/* Handlers. */
static int pass(Rec *r, Reg *f, Ctx *c, void *d) { note(f->user << 16 | r->flags); return 1; }
static int catches(Rec *r, Reg *f, Ctx *c, void *d) {
    note(f->user << 16 | r->flags);
    if (unwinding(r)) return 1;
    RtlUnwind(f, 0, r, 0);
    go_catch(f, r->code);
}
/* As catches, and a "catch block" run as __CxxFrameHandler3 runs it: on
   the handler's stack, before ESP goes up, the chain's frames under the
   handler (the system's guard) put back after RtlUnwind took them off, the
   frame's state saying it's in its catch (0x100). */
static u32 raises(u32 code) { RaiseException(code, 0, 0, 0); return 0; }
static int throws_in_catch(Rec *r, Reg *f, Ctx *c, void *d) {
    note(f->user << 16 | r->flags);
    if (unwinding(r) || f->user & 0x100) return 1;
    Reg *under;
    __asm__ volatile("movl %%fs:0, %0" : "=r"(under));
    RtlUnwind(f, 0, r, 0);
    under->next = f;
    __asm__ volatile("movl %0, %%fs:0" : : "r"(under));
    f->user |= 0x100;
    u32 caught = 0;
    u32 v = try_call(raises, 0xE0000050, catches, 9, &caught); /* its own */
    note(v & 0xFFFF);
    raises(0xE0000051); /* past it */
    go_catch(f, 0);
}
static int throws_in_search(Rec *r, Reg *f, Ctx *c, void *d) {
    note(f->user << 16 | r->flags);
    if (!unwinding(r) && r->code == 0xE0000001) raises(0xE0000002);
    return 1;
}
/* A __finally that itself catches further out. */
static Reg *outer;
static int unwinds_further(Rec *r, Reg *f, Ctx *c, void *d) {
    note(f->user << 16 | r->flags);
    if (unwinding(r)) { RtlUnwind(outer, 0, 0, 0); go_catch(outer, 0x77); }
    return 1;
}
static int catches_quietly(Rec *r, Reg *f, Ctx *c, void *d) {
    if (unwinding(r)) return 1;
    RtlUnwind(f, 0, r, 0);
    go_catch(f, r->code);
}
/* Up without RtlUnwind (a hand-written frame's way). */
static int just_goes(Rec *r, Reg *f, Ctx *c, void *d) { go_catch(f, r->code); }
static int sets_and_goes_on(Rec *r, Reg *f, Ctx *c, void *d) {
    note(f->user << 16 | r->flags);
    __asm__ volatile("fninit; fldpi; fldpi");
    c->eax = c->ebx + r->p[1];
    return 0;
}
static int wrong(Rec *r, Reg *f, Ctx *c, void *d) {
    note(r->code & 0xFFFF);
    return r->code == 0xE0000001 ? 42 : 0;
}

/* Tests: each what the Rust side calls. */
u32 raise_regs(u32);
__asm__(
    ".intel_syntax noprefix\n"
    /* EBX, ESI, EDI, the x87's ST(0) and the flags through an exception
       gone on from: EAX the handler's, 0 if any of them changed. */
    "_raise_regs: push ebx; push esi; push edi; mov ebx, 0x100; mov esi, 0x51; mov edi, 0xD1\n"
    "fld1; push 7; push 5; mov eax, esp; push eax; push 2; push 0; push 0xE0000001\n"
    "std; call _RaiseException@16; pushfd; cld; pop edx; mov [esp+4], eax\n"
    "fld1; fcompp; fnstsw ax; and eax, 0x4500; cmp eax, 0x4000; jne 2f\n"
    "test edx, 0x400; je 2f\n"
    "cmp ebx, 0x100; jne 2f; cmp esi, 0x51; jne 2f; cmp edi, 0xD1; jne 2f\n"
    "mov eax, [esp+4]; jmp 3f\n"
    "2: xor eax, eax\n"
    "3: add esp, 8; pop edi; pop esi; pop ebx; ret\n"
    ".att_syntax\n");
API u32 t_continue(u32 a) { u32 c = 0; return try_call(raise_regs, 0, sets_and_goes_on, 1, &c) | c << 16; }
static u32 inner(u32 a) { u32 c = 0; return try_call(raises, 0xE0000001, pass, 1, &c); }
static u32 middle(u32 a) { u32 c = 0; return try_call(inner, a, pass, 2, &c); }
API u32 t_nested(u32 a) { u32 c = 0, v = try_call(middle, 0, catches, 3, &c); return c ? v : 0; }
static u32 in_catch(u32 a) { u32 c = 0; return try_call(raises, 0xE0000001, throws_in_catch, 2, &c); }
API u32 t_throw_in_catch(u32 a) { u32 c = 0, v = try_call(in_catch, 0, catches, 3, &c); return c ? v : 0; }
static u32 in_search(u32 a) { u32 c = 0; return try_call(raises, 0xE0000001, throws_in_search, 2, &c); }
API u32 t_throw_in_search(u32 a) { u32 c = 0, v = try_call(in_search, 0, catches, 3, &c); return c ? v : 0; }
static u32 collided_in(u32 a) { u32 c = 0; return try_call(raises, 0xE0000001, unwinds_further, 1, &c); }
static u32 collided_mid(u32 a) { u32 c = 0; return try_call(collided_in, 0, catches, 2, &c); }
static u32 collided_out(u32 a) {
    __asm__ volatile("movl %%fs:0, %0" : "=r"(outer));
    return collided_mid(a);
}
API u32 t_collided(u32 a) { u32 c = 0, v = try_call(collided_out, 0, pass, 3, &c); return c ? v : 0; }
API u32 t_wrong(u32 a) { u32 c = 0; return try_call(inner, 0, wrong, 1, &c); }

/* n throws, each from `how`: how many were caught. */
static u32 by_host(u32 code) { return HostCall(raises, code); }
static u32 by_host_twice(u32 code) { return HostCall(by_host, code); }
static u32 from(u32 how) {
    HostMark();
    switch (how & 15) {
    case 0: return raises(0xE0000010);
    case 1: return by_host(0xE0000010);
    case 2: return by_host_twice(0xE0000010);
    case 3: return *(volatile u32 *)0x40;
    }
    return 0;
}
API u32 t_loop(u32 n, u32 how) {
    u32 good = 0;
    while (n--) {
        u32 c = 0;
        u32 v = try_call(from, how, how & 16 ? (Handler *)just_goes : (Handler *)catches_quietly, 1, &c);
        good += c && v == (how == 3 ? 0xC0000005 : 0xE0000010);
    }
    return good;
}
/* The guest returning to the host right after a catch past a host's call,
   no function of the host's in between: whose return it is. */
API u32 t_returns(u32 a) { u32 c = 0, v = try_call(by_host, 0xE0000010, just_goes, 1, &c); return c ? v : 0; }
API u32 t_returns_through(u32 a) { return HostCall((Fn *)t_returns, 0) + 1; }

/* A longjmp's RtlUnwind: no record, a value given back. */
static u32 long_in(u32 a) {
    u32 v;
    __asm__ volatile("push $0x1234; push $0; push $0; push %1; call _RtlUnwind@16" : "=a"(v) : "r"(outer) : "ecx", "edx", "memory");
    note(v);
    go_catch(outer, v);
}
static u32 long_mid(u32 a) { u32 c = 0; return try_call(long_in, 0, pass, 1, &c); }
static u32 long_out(u32 a) {
    __asm__ volatile("movl %%fs:0, %0" : "=r"(outer));
    return HostCall(long_mid, a);
}
API u32 t_longjmp(u32 a) { u32 c = 0, v = try_call(long_out, 0, pass, 2, &c); return c ? v : 0; }

/* Faults. Each function's own way to go wrong; the handler notes what it
   was, and with `user` 1 mends the registers and has it done again. */
API u32 fault[8];
static u32 scratch[64];
static int mends(Rec *r, Reg *f, Ctx *c, void *d) {
    if (unwinding(r)) return 1;
    fault[0] = r->code; fault[1] = r->n; fault[2] = r->p[0]; fault[3] = r->p[1];
    fault[4] = r->address - c->eip; fault[5] = c->eax; fault[6] = c->ebx; fault[7] = c->ecx;
    if (!f->user) { RtlUnwind(f, 0, r, 0); go_catch(f, r->code); }
    switch (r->code) {
    case 0xC0000094: case 0xC0000095: c->edx = 0; c->esi = 2; break;
    case 0xC000001D: c->eip += 2; break;
    case 0x80000003: c->eip += 1; break;
    default: c->edi = (u32)scratch;
    }
    return 0;
}
/* EDI the pointer, ESI a divisor; what each gives in EAX tells that the
   registers were right where it went wrong. */
#define FAULT(name, body) u32 name(u32); __asm__(".intel_syntax noprefix\n" \
    "_" #name ": push ebx; push esi; push edi; mov edi, [esp+16]; mov eax, 0x10; mov ebx, 0x20; mov ecx, 3; xor edx, edx; xor esi, esi\n" \
    "add eax, 1; add ebx, eax; push eax\n" body "\npop edx; add eax, edx; add eax, ebx; pop edi; pop esi; pop ebx; ret\n.att_syntax\n");
FAULT(f_read, "mov eax, [edi+8]")
FAULT(f_write, "mov [edi+8], eax; mov eax, [edi+8]")
FAULT(f_fpu, "fninit; fld1; fadd st, st; fadd dword ptr [edi+16]; fistp dword ptr [edi+20]; mov eax, [edi+20]")
FAULT(f_movs, "push edi; cld; lea esi, [_scratch]; rep movsd; pop edi; mov eax, ecx")
FAULT(f_divide, "div esi")
FAULT(f_overflow, "mov edx, 9; mov esi, 1; idiv esi")
FAULT(f_illegal, "ud2")
FAULT(f_break, "int3")
FAULT(f_call, "sub esp, 4; mov [esp], edi; ret")
static Fn *const faults[] = { f_read, f_write, f_fpu, f_movs, f_divide, f_overflow, f_illegal, f_break, f_call };
API u32 t_fault(u32 which, u32 at, u32 mend) {
    u32 c = 0;
    scratch[2] = 0x1000; scratch[4] = 0x40400000; /* 3.0f */
    return try_call(faults[which], at, mends, mend, &c);
}

/* The filter. */
API u32 filtered;
static __attribute__((stdcall)) int filter(void **p) {
    Rec *r = p[0]; Ctx *c = p[1];
    filtered = r->code; c->eax = 0x99;
    return -1;
}
API u32 t_filter(u32 a) {
    void *was = SetUnhandledExceptionFilter(filter);
    u32 v = raises(0xE0000033);
    u32 same = SetUnhandledExceptionFilter(was) == (void *)filter;
    return filtered == 0xE0000033 && same;
}

/* A frame of a module on msvcr80 (Game.dll's): its destructors run as an
   exception of ours passes. */
__declspec(dllimport) void __CxxFrameHandler3(void);
static void __attribute__((used)) destroyed(u32 ebp, u32 which) { note(which << 16 | (*(u32 *)(ebp - 16) & 0xFFFF)); }
struct { int to; void *action; } unwind_map[3] __attribute__((used));
u32 func_info[9] __attribute__((used)) = { 0x19930522, 3, (u32)unwind_map, 0, 0, 0, 0, 0, 1 };
extern char destroy0[], destroy2[];
u32 game_frame(u32);
__asm__(
    ".intel_syntax noprefix\n"
    "_game_handler: mov eax, offset _func_info; jmp dword ptr [__imp____CxxFrameHandler3]\n"
    "_game_frame: push ebp; mov ebp, esp; push 2; push offset _game_handler; push fs:[0]; mov fs:[0], esp\n"
    "push 0xBEEF; push [ebp+8]; call _by_host; add esp, 8\n"
    "mov ecx, [ebp-12]; mov fs:[0], ecx; mov esp, ebp; pop ebp; ret\n"
    "_destroy0: push 0; push ebp; call _destroyed; add esp, 8; ret\n"
    "_destroy2: push 2; push ebp; call _destroyed; add esp, 8; ret\n"
    ".att_syntax\n");
API u32 t_game_frame(u32 a) {
    unwind_map[0].to = -1; unwind_map[0].action = destroy0;
    unwind_map[1].to = 0; unwind_map[1].action = 0;
    unwind_map[2].to = 1; unwind_map[2].action = destroy2;
    u32 c = 0, v = try_call(game_frame, 0xE0000010, catches, 3, &c);
    return c ? v : 0;
}

/* Nobody's: a C++ throw of a std::runtime_error as MSVC has it. */
static struct { void *vt; void *spare; char name[32]; } t_error = { 0, 0, ".?AVruntime_error@std@@" }, t_base = { 0, 0, ".?AVexception@std@@" };
static u32 c_error[7] = { 0, (u32)&t_error, 0, -1, 0, 12, 0 }, c_base[7] = { 0, (u32)&t_base, 0, -1, 0, 12, 0 };
static u32 types[3] = { 2, (u32)c_error, (u32)c_base };
static u32 info[4] = { 0, 0, 0, (u32)types };
static struct { void *vt; const char *what; u32 free; } object = { 0, "out of luck", 0 };
API u32 t_unhandled(u32 how) {
    u32 p[3] = { 0x19930520, (u32)&object, (u32)info }, c = 0;
    if (how == 1) return try_call(f_read, 0, pass, 1, &c);
    RaiseException(0xE06D7363, 1, 3, p);
    return 0;
}

int __attribute__((stdcall)) DllMain(void *m, u32 why, void *r) { return 1; }
