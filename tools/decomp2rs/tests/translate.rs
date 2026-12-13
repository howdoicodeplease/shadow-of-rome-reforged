//! Translator checks on small hand-written sources (no game data).

use decomp2rs::driver::{translate_one, Entry};
use decomp2rs::emit::SorTypes;

/// Writes `src` as a one-function decomp file and translates it.
fn translate(name: &str, symbol: &str, src: &str) -> String {
    translate_with(name, symbol, src, &[])
}

fn translate_with(name: &str, symbol: &str, src: &str, syms: &[(&str, u32)]) -> String {
    let dir = std::env::temp_dir().join(format!("decomp2rs-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(dir.join("t")).unwrap();
    std::fs::write(dir.join("t").join(format!("{name}.cpp")), src).unwrap();
    let e = Entry {
        addr: 0x100000,
        size: 4,
        symbol: symbol.to_string(),
        source: format!("t/{name}.cpp"),
        syms: syms.iter().map(|&(n, a)| (n.to_string(), a)).collect(),
    };
    let r = translate_one(&e, &dir, &SorTypes::default());
    std::fs::remove_dir_all(&dir).ok();
    r.unwrap_or_else(|err| panic!("{name}: {err}")).code
}

#[test]
fn float_copy_keeps_raw_bits() {
    let code = translate(
        "copy",
        "copy__FPfPf",
        "void copy(float *d, float *s) { d[1] = s[2]; }",
    );
    assert!(code.contains("m.r_u32("), "{code}");
    assert!(!code.contains("r_f32"), "{code}");
}

#[test]
fn multiply_operands_follow_mwcc_order() {
    // Retail: mul x,y; mul z,(xy); mul sg,(..); mul 8.0,(..).
    let code = translate(
        "box",
        "box__FPfffff",
        "void box(float *o, float sg, float x, float y, float z) { o[0] = x * y * z * sg * 8.0f; }",
    );
    let code: String = code.split_whitespace().collect();
    assert!(code.contains("(sg*(z*(x*y)))"), "{code}");
    assert!(code.contains("/*8.0*/*(sg"), "{code}");
}

#[test]
fn load_times_variable_keeps_order() {
    let code = translate(
        "scale",
        "scale__FPfPff",
        "void scale(float *q, float *v, float s) { q[0] = v[0] * s; }",
    );
    let code: String = code.split_whitespace().collect();
    assert!(code.contains("(m.r_f32(v)*s)"), "{code}");
}

#[test]
fn product_sums_fuse_into_madd() {
    let code = translate(
        "dot",
        "dot__FPfPfPf",
        "void dot(float *o, float *a, float *b) { o[0] = a[0] * b[0] + a[1] * b[1]; }",
    );
    assert!(code.contains(".mul_add("), "{code}");
}

#[test]
fn sum_accumulator_is_a_plain_add() {
    // Retail 0x23c0a0: adda (p*x),(q*y); madd r*z.
    let code = translate(
        "plane",
        "plane__FPffff",
        "void plane(float *s, float x, float y, float z) { s[3] = s[0] * x + s[1] * y + s[2] * z; }",
    );
    assert_eq!(code.matches(".mul_add(").count(), 1, "{code}");
}

#[test]
fn repeated_products_are_not_fused() {
    let code = translate(
        "cse",
        "cse__FPfff",
        "void cse(float *o, float y, float z) { o[0] = y * y + z * z; o[1] = y * y + z * z; }",
    );
    assert!(!code.contains("mul_add"), "{code}");
}

#[test]
fn loops_are_budgeted() {
    let code = translate(
        "count",
        "count__FPii",
        "int count(int *p, int n) { int s = 0; for (int i = 0; i < n; i++) s += p[i]; return s; }",
    );
    assert!(code.contains("m.step()"), "{code}");
}

#[test]
fn default_arm_comes_last() {
    let code = translate(
        "sw",
        "sw__Fi",
        "int sw(int x) { switch (x) { default: return 9; case 1: return 1; case 2: return 2; } }",
    );
    let def = code.find("_ =>").expect("default arm");
    let one = code.find("1i32 =>").expect("case 1");
    assert!(one < def, "{code}");
}

#[test]
fn bitfield_store_touches_one_byte() {
    let code = translate(
        "bf",
        "bf__FP1S",
        "struct S { unsigned int a : 3; unsigned int b : 5; unsigned int c : 8; };\nvoid bf(S *s) { s->c = 7; }",
    );
    assert!(code.contains("m.w_u8("), "{code}");
    assert!(!code.contains("m.w_u32("), "{code}");
}

#[test]
fn struct_copy_skips_padding() {
    let code = translate(
        "cp",
        "cp__FP1TP1T",
        "struct T { char a; int b; char c; };\nvoid cp(T *d, T *s) { *d = *s; }",
    );
    // a at 0, b at 4..8, c at 8: padding 1..4 and 9..12 are not copied.
    assert!(code.contains("m.copy(__d, __s, 1)"), "{code}");
    assert!(
        code.contains("__d.wrapping_add(4), __s.wrapping_add(4), 5)"),
        "{code}"
    );
}

#[test]
fn empty_base_takes_no_space() {
    let code = translate(
        "eb",
        "set__1DFv",
        "class B { public: void f(); };\nclass D : public B { public: unsigned char a; unsigned char r; void set(); };\nvoid D::set() { r = 1; }",
    );
    // r sits at +1: the empty base B adds nothing.
    assert!(code.contains("this.wrapping_add(1 /* D::r */)"), "{code}");
}

#[test]
fn goto_into_a_nested_block_is_lowered() {
    let code = translate(
        "gt",
        "g__Fi",
        "int g(int x) { if (x) { if (x > 2) goto out; x = 5; out: x += 1; } return x; }",
    );
    assert!(code.contains("__pc"), "{code}");
}

#[test]
fn vu0_asm_helpers_call_value_level_ports() {
    let code = translate(
        "va",
        "a__FPfPfPf",
        "inline void Vu0AddVector(float* v0, const float* v1, const float* v2) {\n  asm volatile(\"lqc2 vf1,0(%1)\\n\\tlqc2 vf2,0(%2)\\n\\tvadd.xyzw vf3,vf1,vf2\\n\\tsqc2 vf3,0(%0)\" : : \"r\"(v0), \"r\"(v1), \"r\"(v2) : \"memory\");\n}\nvoid a(float *x, float *y, float *z) { Vu0AddVector(x, y, z); }",
    );
    assert!(code.contains("crate::vu0lib::vu0_add_vector("), "{code}");
    assert!(!code.contains("lqc2"), "{code}");
}

#[test]
fn double_maths_calls_the_soft_double_runtime() {
    let code = translate(
        "dp",
        "d__FPff",
        "void d(float *p, float x) { p[0] = 50.0 + x; p[1] += 0.1 * x; }",
    );
    // `50.0 + x`: fptodp, dpadd with the constant first, then dptofp.
    assert!(code.contains("m.fptodp("), "{code}");
    assert!(code.contains("let __x = 0x4049000000000000u64"), "{code}");
    assert!(code.contains("m.dp_add(__x, __y)"), "{code}");
    assert!(code.contains("m.dptofp("), "{code}");
    // `f += d` narrows the product first and adds in single precision.
    assert!(code.contains("m.dp_mul(__x, __y)"), "{code}");
}

#[test]
fn placement_new_calls_operator_new_then_stores_vtables() {
    let code = translate_with(
        "pn",
        "f__FPv",
        "void *operator new(unsigned int, void *);\nclass B { public: int x; virtual void v(); };\nclass D : public B { public: virtual void v(); };\nvoid f(void *p) { new (p) D; }",
        &[("__nw__FUiPv", 0x226b20), ("__vt__1B", 0x4b0940), ("__vt__1D", 0x4b0950)],
    );
    assert!(code.contains("m.call(0x226b20"), "{code}");
    assert!(code.contains("if __r != 0"), "{code}");
    // Base vtable first, then the derived one, at the same vptr slot.
    let b = code.find("0x4b0940u32").expect("base vtable");
    let d = code.find("0x4b0950u32").expect("derived vtable");
    assert!(b < d, "{code}");
}

#[test]
fn member_function_pointer_table_calls_ptmf_scall() {
    let code = translate_with(
        "pm",
        "run__1CFv",
        "class C { public: unsigned char i; void run(); void a(); void b(); };\nvoid C::run() { void (C::*t[2])(void) = { &C::a, &C::b }; (this->*t[i])(); }",
        &[("a__1CFv", 0x200000), ("b__1CFv", 0x200100)],
    );
    assert!(
        code.contains("m.w_i32(__a.wrapping_add(4), -1i32)"),
        "{code}"
    );
    assert!(code.contains("m.call(0x100390"), "{code}");
    // The entry's address goes third, after `this` and `$a1`.
    assert!(code.contains("rt::sx(0u32)"), "{code}");
    let call = &code[code.find("m.call(0x100390").unwrap()..];
    assert_eq!(
        call[..call.find(']').unwrap()].matches(',').count(),
        3,
        "{code}"
    );
}

#[test]
fn negative_pad_wraps_the_layout() {
    let code = translate(
        "wl",
        "f__FP1S",
        "struct M { char p[0x84]; };\nstruct S { char a[0x50]; M m; char pad[0x90 - 0x50 - sizeof(M)]; float x; };\nvoid f(S *s) { s->x = 1.0f; }",
    );
    assert!(code.contains("0x90 /* S::x */"), "{code}");
}

#[test]
fn reference_parameters_pass_addresses() {
    let code = translate(
        "rf",
        "f__FPi",
        "inline void bump(int *&p) { p = p + 1; }\nvoid f(int *q) { bump(q); *q = 0; }",
    );
    assert!(code.contains("fp"), "{code}");
}

#[test]
fn static_member_uses_mangled_defsym() {
    // A class's static data member is defined elsewhere; the build names its
    // address under the mangled `member__<len>Class` symbol.
    let code = translate_with(
        "static_member",
        "init__4BaseFv",
        r#"
void Fn0(int *);
class Base {
public:
    static void (*mpTbl[])(int *);
    void init(void);
};
void Base::init(void)
{
    mpTbl[2] = Fn0;
}
"#,
        &[("mpTbl__4Base", 0x4fe700), ("Fn0__FPi", 0x190850)],
    );
    assert!(code.contains("0x4fe700"), "{code}");
    assert!(code.contains("0x190850"), "{code}");
}

#[test]
fn overload_declared_elsewhere_keeps_its_type() {
    // The 3-argument overload is only declared here; the call must use its
    // declared parameters, not those of the 1-argument body in this unit.
    let code = translate_with(
        "overload_decl",
        "f__1AFPi",
        r#"
class A {
public:
    int f(int *p, float r, float s);
    int f(int *p);
};
int A::f(int *p)
{
    return f(p, 1.0f, 2.0f);
}
"#,
        &[("f__1AFPiff", 0x1b54c0), ("f__1AFPi", 0x100000)],
    );
    assert!(code.contains("m.call(0x1b54c0"), "{code}");
}

#[test]
fn typeof_takes_the_type_of_its_expression() {
    // `__typeof__(i * 14)` is `int`; `__typeof__(p->c)` is the member's type.
    let code = translate(
        "typeof",
        "f__FP1Si",
        r#"
struct S { unsigned char c; int pad; };
int f(S *p, int i)
{
    __typeof__(i * 14) a;
    __typeof__(p->c) b;
    a = i * 14;
    b = p->c;
    return a + b;
}
"#,
    );
    assert!(code.contains("let mut a: i32"), "{code}");
    assert!(code.contains("let mut b: u8"), "{code}");
}

#[test]
fn static_locals_and_strings_use_data_and_rodata() {
    // `--data`/`--rodata` give where the unit's sections start; a function
    // defined in the unit and used as a value gets its `--callee` address.
    let code = translate_with(
        "sections",
        "f__FPFi_iPci",
        r#"
extern "C" char *strcpy(char *, const char *);
int g(int x) { return x; }
void h(int (*cb)(int));
void f(char *dst, int i)
{
    static int tbl_a[2] = { 1, 2 };
    static float tbl_b[4] = { 1.0f, 2.0f, 3.0f, 4.0f };
    tbl_b[i & 3] = 0.0f;
    strcpy(dst, "abc");
    h(g);
}
"#,
        &[
            ("@data", 0x459da4),
            ("@rodata", 0x4a0ae0),
            ("strcpy", 0x127870),
            ("g__Fi", 0x32fdf0),
            ("h__FPFi_i", 0x200000),
        ],
    );
    assert!(code.contains("0x459dacu32"), "{code}"); // tbl_b after tbl_a, 4-aligned
    assert!(code.contains("0x4a0ae0u32"), "{code}");
    assert!(code.contains("0x32fdf0u32"), "{code}");
}

#[test]
fn c_parameter_named_this() {
    // A member written out in C with an explicit `this` parameter.
    let code = translate(
        "c_this",
        "get__1AFv",
        r#"
struct A { int pad; int n; };
int get__1AFv(struct A *this)
{
    return this->n;
}
"#,
    );
    assert!(code.contains("m.r_i32(this.wrapping_add(4"), "{code}");
}

#[test]
fn long_to_float_calls_floatdisf() {
    // MWCC converts a 64-bit integer to float through libgcc.
    let code = translate_with(
        "floatdisf",
        "f__Fl",
        "float f(signed long x)\n{\n    return (float)x;\n}\n",
        &[("__floatdisf", 0x12b410)],
    );
    assert!(code.contains("m.call(0x12b410"), "{code}");
}

#[test]
fn long_multiply_and_divide_call_libgcc() {
    // MWCC multiplies and divides 64-bit integers through libgcc.
    let code = translate_with(
        "muldi",
        "f__Fll",
        "int f(long a, long b)\n{\n    return a * b / 100;\n}\n",
        &[("__muldi3", 0x129ae0), ("__divdi3", 0x129b58)],
    );
    let mul = code.find("m.call(0x129ae0").expect("__muldi3");
    let div = code.find("m.call(0x129b58").expect("__divdi3");
    assert!(mul < div || code.matches("m.call(").count() == 2, "{code}");
}

#[test]
fn brace_elision_fills_nested_arrays() {
    // `{0}` for a matrix zeroes it; `{1.0f, 2.0f}` fills m[0][0], m[0][1].
    let code = translate_with(
        "elide",
        "f__FPf",
        "void g(float (*)[4]);\nvoid f(float *o)\n{\n    float m[4][4] = { 1.0f, 2.0f };\n    g(m);\n}\n",
        &[("g__FPA4_f", 0x200000)],
    );
    assert!(code.contains("0x3f800000"), "{code}");
    assert!(code.contains("0x40000000"), "{code}");
}

#[test]
fn aligned_typedef_locals_are_aligned_in_the_frame() {
    // `lq`/`sq` ignore the low address bits, so a 16-byte-aligned vector
    // local must sit on a 16-byte boundary of the port's frame too.
    let code = translate_with(
        "align",
        "f__FPf",
        "typedef float V4[4] __attribute__((aligned(16)));\nvoid g(float *, float *);\nvoid f(float *o)\n{\n    int k[1];\n    V4 v;\n    g(v, (float *)k);\n}\n",
        &[("g__FPfPf", 0x200000)],
    );
    assert!(code.contains("(fp + 0x10)"), "{code}");
    assert!(!code.contains("(fp + 0x4)"), "{code}");
}

#[test]
fn and_or_right_operand_side_effects_stay_conditional() {
    // `Pl_search_ck`: the call runs only when the flag test passes.
    let code = translate_with(
        "shortcut",
        "shortcut__FPi",
        "extern \"C\" int probe__Fv();\n\
         unsigned int shortcut(int *p) { int b; unsigned int r;\n\
           if ((p[1] & 4) != 0 && (b = probe__Fv(), b != 0)) { r = 1; } else { r = 0; }\n\
           return r; }",
        &[("probe__Fv", 0x100100)],
    );
    let flat: String = code.split_whitespace().collect();
    let and = flat
        .find("&&{")
        .unwrap_or_else(|| panic!("call not inside the right operand: {code}"));
    let call = flat.find("0x100100").expect("call");
    assert!(call > and, "call hoisted before the condition: {code}");
}

#[test]
fn conditional_arms_keep_their_side_effects() {
    let code = translate_with(
        "arms",
        "arms__FPii",
        "extern \"C\" int left__Fv(); extern \"C\" int right__Fv();\n\
         int arms(int *p, int c) { int x; return c ? (x = left__Fv(), x + 1) : (x = right__Fv(), x - 1); }",
        &[("left__Fv", 0x100100), ("right__Fv", 0x100200)],
    );
    let flat: String = code.split_whitespace().collect();
    let iff = flat.find("(if").unwrap_or_else(|| panic!("{code}"));
    assert!(flat.find("0x100100").unwrap() > iff, "{code}");
    assert!(
        flat.find("0x100200").unwrap() > flat.find("else").unwrap(),
        "{code}"
    );
}

#[test]
fn linked_fabsf_is_a_real_call() {
    let src = "extern \"C\" float fabsf(float);\n\
               float mag(float *v) { return fabsf(v[0]); }";
    let inline = translate("absin", "mag__FPf", src);
    assert!(inline.contains(".abs()"), "{inline}");
    let called = translate_with("abscall", "mag__FPf", src, &[("fabsf", 0x11f4e8)]);
    assert!(called.contains("0x11f4e8"), "{called}");
    assert!(!called.contains(".abs()"), "{called}");
}

#[test]
fn sqrtf_stays_inline_even_with_a_defsym() {
    let src = "extern \"C\" float sqrtf(float);\n\
               float root(float *v) { return sqrtf(v[0]); }";
    let code = translate_with("sqrtsym", "root__FPf", src, &[("sqrtf", 0x11f300)]);
    assert!(code.contains(".sqrt()"), "{code}");
}

#[test]
fn store_through_a_call_evaluates_the_value_call_first() {
    // Em42_init: get_hit_work_adr(..)->m70 = guard_attr_get(..).
    let code = translate_with(
        "callstore",
        "cs__FPi",
        "extern \"C\" int *slot__Fi(int); extern \"C\" int value__FPi(int *);\n\
         void cs(int *p) { slot__Fi(1)[2] = value__FPi(p); }",
        &[("slot__Fi", 0x100100), ("value__FPi", 0x100200)],
    );
    let v = code.find("0x100200").expect("value call");
    let a = code.find("0x100100").expect("address call");
    assert!(v < a, "{code}");
}

#[test]
fn qualified_method_call_is_not_virtual() {
    // em20_action_rock_catch: pEm->mpMotion->classMOTION_SPLINE::frame_add_set(0, 0).
    let src = "class M { public: virtual void a(); virtual void step(int); };\n\
               void go(M *p) { p->M::step(1); p->step(2); }";
    let code = translate_with("qual", "go__FP1M", src, &[("step__1MFi", 0x100100)]);
    assert!(code.contains("0x100100"), "direct call missing: {code}");
    assert_eq!(code.matches("0x100100").count(), 1, "{code}");
}

#[test]
fn short_tail_call_passes_the_rest_of_the_registers_through() {
    // analog_rad_dist_get: the stub declares 3 arguments; 0x12cad0 takes
    // six integers and a float.
    decomp2rs::emit::set_callee_sigs(decomp2rs::emit::parse_callee_sigs(
        "0x100100\tvoid\tptr,ptr,ptr,int,ptr,ptr,float\n",
    ));
    let code = translate_with(
        "tailthru",
        "wrap",
        "extern \"C\" int inner(void *, int, char *);\n\
         extern \"C\" int wrap(char *self, int a1, int index) {\n\
           int value = *(int *)(self + index * 60);\n\
           return inner(self, a1, self + value); }",
        &[("inner", 0x100100)],
    );
    decomp2rs::emit::set_callee_sigs(Default::default());
    assert!(code.contains("m.call_through(0x100100"), "{code}");
}

#[test]
fn wider_bitfield_packs_into_the_open_bits() {
    let code = translate(
        "wb",
        "set__1CFPv",
        "class C { public: unsigned char a : 1; unsigned char : 7; unsigned int act : 24; short m4; void *p; void set(void *q); };\nvoid C::set(void *q) { p = q; }",
    );
    // act fills bits 8..32 of the word at +0, so m4 is at +4 and p at +8.
    assert!(code.contains("this.wrapping_add(8 /* C::p */)"), "{code}");
}

#[test]
fn fused_constant_product_keeps_its_place() {
    let code = translate(
        "fc",
        "fc__Fff",
        "float fc(float g, float t) { return 1.0f + g * g - 2.0f * g * t; }",
    );
    // msub acc, (2g), t: the constant product is the first factor.
    assert!(code.contains(").mul_sub(t,"), "{code}");
}

#[test]
fn inline_helper_arguments_that_write_go_last_first() {
    let code = translate_with(
        "ih",
        "ih__Fv",
        "extern unsigned int g;\nextern unsigned int out;\ninline unsigned int pick(unsigned int a, unsigned int b) { return a - b; }\nvoid ih(void) { out = pick(g = g + 1, (g = g * 3) >> 3); }",
        &[("g", 0x400000), ("out", 0x400004)],
    );
    // The second argument's write comes first, as MWCC evaluates it.
    let mul = code.find("3u32").expect("second argument");
    let add = code.find("1u32").expect("first argument");
    assert!(mul < add, "{code}");
}

#[test]
fn overload_picks_float_or_integer_by_argument() {
    // Two overloads with the same count differ only in float vs integer
    // parameters; each call must reach the one its arguments fit.
    let code = translate_with(
        "overload_scalar",
        "t__1AFi",
        r#"
class A {
public:
    int set(int v, int n);
    int set(float v, int n);
    int t(int k);
};
int A::t(int k)
{
    float f = 1.5f;
    return set(k, 1) + set(f, 2);
}
"#,
        &[("set__1AFii", 0x22e140), ("set__1AFfi", 0x22e2a0), ("t__1AFi", 0x100000)],
    );
    assert!(code.contains("m.call(0x22e140"), "{code}");
    assert!(code.contains("m.call(0x22e2a0"), "{code}");
}
