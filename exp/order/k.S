.text
.p2align 6
.global k_llvm
k_llvm:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x8,x19
9:
mov w3,#0
mov w15,#-32768
1:
ldr	x16, [x8, w3, uxtw]
eor	x12, x16, x12
add	x10, x10, x9
add	w3, w3, #0x8
adds	w15, w15, #0x8
add	x11, x12, x11
eor	x9, x10, x9, ror #51
ror	x10, x10, #0x20
add	x17, x11, x9
eor	x11, x11, x12, ror #48
eor	x9, x17, x9, ror #47
add	x10, x11, x10
add	x12, x10, x9
eor	x10, x10, x11, ror #43
ror	x11, x17, #0x20
eor	x9, x12, x9, ror #51
add	x11, x10, x11
add	x17, x11, x9
eor	x10, x11, x10, ror #48
ror	x11, x12, #0x20
add	x0, x10, x11
eor	x9, x17, x9, ror #47
ror	x11, x17, #0x20
eor	x12, x0, x10, ror #43
eor	x10, x0, x16
b.ne	1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_original
k_original:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w9,#0
mov w8,#32768
1:
add	w9, w9, #0x8
ldr	x10, [x0, w9, uxtw]
sub	w8, w8, #0x8
eor	x11, x10, x3
add	x3, x11, x7
eor	x7, x3, x11, ror #48
add	x11, x2, x1
ror	x2, x11, #0x20
add	x2, x7, x2
eor	x7, x2, x7, ror #43
eor	x11, x11, x1, ror #51
add	x12, x3, x11
ror	x1, x12, #0x20
add	x1, x7, x1
eor	x3, x1, x7, ror #48
eor	x7, x12, x11, ror #47
add	x11, x2, x7
ror	x2, x11, #0x20
add	x2, x3, x2
eor	x3, x2, x3, ror #43
eor	x11, x11, x7, ror #51
add	x1, x1, x11
ror	x7, x1, #0x20
eor	x2, x2, x10
eor	x1, x1, x11, ror #47
cbnz	w8, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_cranelift
k_cranelift:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
ror	x12, x11, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_asap
k_asap:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_critical
k_critical:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x11, x5, x6
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
sub	w2, w2, #0x8
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_chain
k_chain:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
ror	x12, x11, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
sub	w2, w2, #0x8
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_apart
k_apart:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd0
k_rnd0:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd1
k_rnd1:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd2
k_rnd2:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd3
k_rnd3:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd4
k_rnd4:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd5
k_rnd5:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x9, x8, x4
sub	w2, w2, #0x8
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd6
k_rnd6:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd7
k_rnd7:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
sub	w2, w2, #0x8
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd8
k_rnd8:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd9
k_rnd9:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd10
k_rnd10:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd11
k_rnd11:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd12
k_rnd12:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd13
k_rnd13:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd14
k_rnd14:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd15
k_rnd15:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd16
k_rnd16:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd17
k_rnd17:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd18
k_rnd18:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd19
k_rnd19:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd20
k_rnd20:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd21
k_rnd21:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd22
k_rnd22:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd23
k_rnd23:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd24
k_rnd24:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd25
k_rnd25:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd26
k_rnd26:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd27
k_rnd27:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd28
k_rnd28:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd29
k_rnd29:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd30
k_rnd30:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd31
k_rnd31:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
eor	x15, x11, x6, ror #51
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd32
k_rnd32:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
ror	x12, x11, #0x20
add	x16, x9, x15
sub	w2, w2, #0x8
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd33
k_rnd33:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd34
k_rnd34:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd35
k_rnd35:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd36
k_rnd36:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd37
k_rnd37:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x15, x11, x6, ror #51
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd38
k_rnd38:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd39
k_rnd39:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd40
k_rnd40:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd41
k_rnd41:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd42
k_rnd42:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd43
k_rnd43:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd44
k_rnd44:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
ror	x12, x11, #0x20
add	x13, x10, x12
eor	x15, x11, x6, ror #51
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd45
k_rnd45:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd46
k_rnd46:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd47
k_rnd47:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd48
k_rnd48:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x11, x5, x6
add	x9, x8, x4
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd49
k_rnd49:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd50
k_rnd50:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd51
k_rnd51:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd52
k_rnd52:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x12, x11, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd53
k_rnd53:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd54
k_rnd54:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x15, x11, x6, ror #51
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd55
k_rnd55:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd56
k_rnd56:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd57
k_rnd57:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd58
k_rnd58:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd59
k_rnd59:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd60
k_rnd60:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd61
k_rnd61:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
sub	w2, w2, #0x8
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd62
k_rnd62:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd63
k_rnd63:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd64
k_rnd64:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd65
k_rnd65:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
ror	x17, x16, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd66
k_rnd66:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd67
k_rnd67:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd68
k_rnd68:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd69
k_rnd69:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd70
k_rnd70:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd71
k_rnd71:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x12, x11, #0x20
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd72
k_rnd72:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd73
k_rnd73:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd74
k_rnd74:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd75
k_rnd75:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd76
k_rnd76:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x5, x26, x7
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd77
k_rnd77:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd78
k_rnd78:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd79
k_rnd79:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd80
k_rnd80:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd81
k_rnd81:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd82
k_rnd82:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd83
k_rnd83:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd84
k_rnd84:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd85
k_rnd85:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd86
k_rnd86:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd87
k_rnd87:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd88
k_rnd88:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd89
k_rnd89:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd90
k_rnd90:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd91
k_rnd91:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd92
k_rnd92:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd93
k_rnd93:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd94
k_rnd94:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd95
k_rnd95:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd96
k_rnd96:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd97
k_rnd97:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd98
k_rnd98:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd99
k_rnd99:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd100
k_rnd100:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd101
k_rnd101:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd102
k_rnd102:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd103
k_rnd103:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd104
k_rnd104:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd105
k_rnd105:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd106
k_rnd106:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
sub	w2, w2, #0x8
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd107
k_rnd107:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd108
k_rnd108:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd109
k_rnd109:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
eor	x15, x11, x6, ror #51
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd110
k_rnd110:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd111
k_rnd111:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd112
k_rnd112:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd113
k_rnd113:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd114
k_rnd114:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd115
k_rnd115:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
add	x11, x5, x6
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd116
k_rnd116:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd117
k_rnd117:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd118
k_rnd118:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd119
k_rnd119:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd120
k_rnd120:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd121
k_rnd121:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd122
k_rnd122:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd123
k_rnd123:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd124
k_rnd124:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd125
k_rnd125:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd126
k_rnd126:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd127
k_rnd127:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd128
k_rnd128:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd129
k_rnd129:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd130
k_rnd130:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
sub	w2, w2, #0x8
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd131
k_rnd131:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x17, x16, #0x20
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd132
k_rnd132:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd133
k_rnd133:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd134
k_rnd134:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd135
k_rnd135:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd136
k_rnd136:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd137
k_rnd137:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd138
k_rnd138:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd139
k_rnd139:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd140
k_rnd140:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd141
k_rnd141:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd142
k_rnd142:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd143
k_rnd143:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd144
k_rnd144:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd145
k_rnd145:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd146
k_rnd146:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd147
k_rnd147:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
ror	x12, x11, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd148
k_rnd148:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd149
k_rnd149:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd150
k_rnd150:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd151
k_rnd151:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd152
k_rnd152:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd153
k_rnd153:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd154
k_rnd154:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd155
k_rnd155:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd156
k_rnd156:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd157
k_rnd157:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
ror	x12, x11, #0x20
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd158
k_rnd158:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd159
k_rnd159:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd160
k_rnd160:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd161
k_rnd161:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd162
k_rnd162:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
ror	x12, x11, #0x20
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd163
k_rnd163:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd164
k_rnd164:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd165
k_rnd165:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd166
k_rnd166:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd167
k_rnd167:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd168
k_rnd168:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd169
k_rnd169:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd170
k_rnd170:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd171
k_rnd171:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x15, x11, x6, ror #51
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd172
k_rnd172:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x12, x11, #0x20
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
sub	w2, w2, #0x8
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd173
k_rnd173:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd174
k_rnd174:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd175
k_rnd175:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd176
k_rnd176:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x11, x5, x6
eor	x15, x11, x6, ror #51
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x12, x11, #0x20
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd177
k_rnd177:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
sub	w2, w2, #0x8
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd178
k_rnd178:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd179
k_rnd179:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd180
k_rnd180:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd181
k_rnd181:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd182
k_rnd182:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd183
k_rnd183:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd184
k_rnd184:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd185
k_rnd185:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd186
k_rnd186:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd187
k_rnd187:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd188
k_rnd188:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd189
k_rnd189:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd190
k_rnd190:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd191
k_rnd191:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
sub	w2, w2, #0x8
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd192
k_rnd192:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd193
k_rnd193:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd194
k_rnd194:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd195
k_rnd195:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x27, x24, x23, ror #51
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd196
k_rnd196:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd197
k_rnd197:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd198
k_rnd198:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd199
k_rnd199:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
add	x24, x13, x23
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd200
k_rnd200:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x15, x11, x6, ror #51
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd201
k_rnd201:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x15, x11, x6, ror #51
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd202
k_rnd202:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd203
k_rnd203:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd204
k_rnd204:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd205
k_rnd205:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x12, x11, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd206
k_rnd206:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd207
k_rnd207:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
sub	w2, w2, #0x8
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd208
k_rnd208:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd209
k_rnd209:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd210
k_rnd210:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd211
k_rnd211:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd212
k_rnd212:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
sub	w2, w2, #0x8
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd213
k_rnd213:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd214
k_rnd214:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd215
k_rnd215:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd216
k_rnd216:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd217
k_rnd217:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x15, x11, x6, ror #51
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd218
k_rnd218:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd219
k_rnd219:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd220
k_rnd220:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
add	x9, x8, x4
eor	x10, x9, x8, ror #48
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd221
k_rnd221:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd222
k_rnd222:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd223
k_rnd223:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd224
k_rnd224:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd225
k_rnd225:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd226
k_rnd226:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd227
k_rnd227:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x11, x5, x6
sub	w2, w2, #0x8
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd228
k_rnd228:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
eor	x15, x11, x6, ror #51
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd229
k_rnd229:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd230
k_rnd230:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
ror	x12, x11, #0x20
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
ror	x17, x16, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd231
k_rnd231:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd232
k_rnd232:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd233
k_rnd233:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd234
k_rnd234:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd235
k_rnd235:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x12, x11, #0x20
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd236
k_rnd236:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd237
k_rnd237:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd238
k_rnd238:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd239
k_rnd239:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
eor	x15, x11, x6, ror #51
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x23, x16, x15, ror #47
eor	x22, x21, x14, ror #48
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd240
k_rnd240:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x15, x11, x6, ror #51
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd241
k_rnd241:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd242
k_rnd242:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
ror	x12, x11, #0x20
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd243
k_rnd243:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x15, x11, x6, ror #51
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
sub	w2, w2, #0x8
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd244
k_rnd244:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd245
k_rnd245:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd246
k_rnd246:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd247
k_rnd247:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
ror	x12, x11, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd248
k_rnd248:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_rnd249
k_rnd249:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy0
k_noisy0:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy1
k_noisy1:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy2
k_noisy2:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy3
k_noisy3:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy4
k_noisy4:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy5
k_noisy5:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy6
k_noisy6:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy7
k_noisy7:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy8
k_noisy8:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy9
k_noisy9:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy10
k_noisy10:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy11
k_noisy11:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy12
k_noisy12:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy13
k_noisy13:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy14
k_noisy14:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy15
k_noisy15:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy16
k_noisy16:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy17
k_noisy17:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy18
k_noisy18:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy19
k_noisy19:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy20
k_noisy20:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy21
k_noisy21:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy22
k_noisy22:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy23
k_noisy23:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy24
k_noisy24:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy25
k_noisy25:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy26
k_noisy26:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy27
k_noisy27:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy28
k_noisy28:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy29
k_noisy29:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy30
k_noisy30:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy31
k_noisy31:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy32
k_noisy32:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy33
k_noisy33:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy34
k_noisy34:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy35
k_noisy35:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy36
k_noisy36:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy37
k_noisy37:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy38
k_noisy38:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy39
k_noisy39:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy40
k_noisy40:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy41
k_noisy41:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy42
k_noisy42:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy43
k_noisy43:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy44
k_noisy44:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy45
k_noisy45:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy46
k_noisy46:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy47
k_noisy47:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy48
k_noisy48:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy49
k_noisy49:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy50
k_noisy50:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy51
k_noisy51:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy52
k_noisy52:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy53
k_noisy53:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy54
k_noisy54:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy55
k_noisy55:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy56
k_noisy56:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy57
k_noisy57:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy58
k_noisy58:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy59
k_noisy59:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy60
k_noisy60:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy61
k_noisy61:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy62
k_noisy62:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy63
k_noisy63:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy64
k_noisy64:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy65
k_noisy65:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy66
k_noisy66:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy67
k_noisy67:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy68
k_noisy68:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy69
k_noisy69:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy70
k_noisy70:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy71
k_noisy71:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy72
k_noisy72:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy73
k_noisy73:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy74
k_noisy74:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy75
k_noisy75:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy76
k_noisy76:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy77
k_noisy77:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy78
k_noisy78:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy79
k_noisy79:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy80
k_noisy80:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy81
k_noisy81:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy82
k_noisy82:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy83
k_noisy83:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy84
k_noisy84:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy85
k_noisy85:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy86
k_noisy86:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy87
k_noisy87:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy88
k_noisy88:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy89
k_noisy89:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy90
k_noisy90:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy91
k_noisy91:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy92
k_noisy92:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy93
k_noisy93:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy94
k_noisy94:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy95
k_noisy95:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy96
k_noisy96:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy97
k_noisy97:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy98
k_noisy98:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy99
k_noisy99:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy100
k_noisy100:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy101
k_noisy101:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy102
k_noisy102:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy103
k_noisy103:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy104
k_noisy104:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy105
k_noisy105:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy106
k_noisy106:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy107
k_noisy107:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy108
k_noisy108:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
eor	x6, x28, x27, ror #47
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy109
k_noisy109:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
add	x21, x14, x17
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy110
k_noisy110:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy111
k_noisy111:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy112
k_noisy112:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy113
k_noisy113:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy114
k_noisy114:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
add	x11, x5, x6
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy115
k_noisy115:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x6, x28, x27, ror #47
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy116
k_noisy116:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
ror	x25, x24, #0x20
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy117
k_noisy117:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy118
k_noisy118:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy119
k_noisy119:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy120
k_noisy120:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy121
k_noisy121:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy122
k_noisy122:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy123
k_noisy123:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy124
k_noisy124:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy125
k_noisy125:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy126
k_noisy126:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy127
k_noisy127:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy128
k_noisy128:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy129
k_noisy129:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy130
k_noisy130:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy131
k_noisy131:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy132
k_noisy132:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy133
k_noisy133:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x23, x16, x15, ror #47
eor	x10, x9, x8, ror #48
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy134
k_noisy134:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
ror	x4, x28, #0x20
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy135
k_noisy135:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy136
k_noisy136:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy137
k_noisy137:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
sub	w2, w2, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy138
k_noisy138:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy139
k_noisy139:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy140
k_noisy140:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x13, x10, x12
eor	x14, x13, x10, ror #43
add	x24, x13, x23
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy141
k_noisy141:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy142
k_noisy142:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
sub	w2, w2, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x21, x14, x17
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
ror	x4, x28, #0x20
eor	x6, x28, x27, ror #47
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy143
k_noisy143:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
eor	x14, x13, x10, ror #43
add	x24, x13, x23
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy144
k_noisy144:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
sub	w2, w2, #0x8
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
ror	x12, x11, #0x20
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
add	x16, x9, x15
eor	x10, x9, x8, ror #48
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
add	x21, x14, x17
ror	x25, x24, #0x20
add	x28, x21, x27
eor	x22, x21, x14, ror #48
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy145
k_noisy145:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	w1, w1, #0x8
add	x11, x5, x6
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
add	x13, x10, x12
ror	x17, x16, #0x20
add	x24, x13, x23
eor	x27, x24, x23, ror #51
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x22, x21, x14, ror #48
add	x28, x21, x27
add	x26, x22, x25
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy146
k_noisy146:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
sub	w2, w2, #0x8
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x3, x26, x22, ror #43
eor	x5, x26, x7
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy147
k_noisy147:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	w1, w1, #0x8
ldr	x7, [x0, w1, uxtw]
add	x11, x5, x6
sub	w2, w2, #0x8
eor	x15, x11, x6, ror #51
ror	x12, x11, #0x20
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x13, x10, x12
add	x16, x9, x15
ror	x17, x16, #0x20
eor	x14, x13, x10, ror #43
eor	x23, x16, x15, ror #47
add	x24, x13, x23
eor	x27, x24, x23, ror #51
ror	x25, x24, #0x20
add	x21, x14, x17
eor	x22, x21, x14, ror #48
add	x26, x22, x25
add	x28, x21, x27
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy148
k_noisy148:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
add	x11, x5, x6
ror	x12, x11, #0x20
sub	w2, w2, #0x8
add	w1, w1, #0x8
eor	x15, x11, x6, ror #51
ldr	x7, [x0, w1, uxtw]
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
eor	x23, x16, x15, ror #47
ror	x17, x16, #0x20
add	x13, x10, x12
add	x24, x13, x23
eor	x14, x13, x10, ror #43
add	x21, x14, x17
ror	x25, x24, #0x20
eor	x27, x24, x23, ror #51
add	x28, x21, x27
ror	x4, x28, #0x20
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
.p2align 6
.global k_noisy149
k_noisy149:
stp x19,x20,[sp,#-16]!
stp x21,x22,[sp,#-16]!
stp x23,x24,[sp,#-16]!
stp x25,x26,[sp,#-16]!
stp x27,x28,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x8,#617
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
9:
mov w1,#0
mov w2,#32768
1:
sub	w2, w2, #0x8
add	x11, x5, x6
add	w1, w1, #0x8
ror	x12, x11, #0x20
ldr	x7, [x0, w1, uxtw]
eor	x15, x11, x6, ror #51
eor	x8, x7, x3
add	x9, x8, x4
eor	x10, x9, x8, ror #48
add	x16, x9, x15
add	x13, x10, x12
ror	x17, x16, #0x20
eor	x23, x16, x15, ror #47
add	x24, x13, x23
ror	x25, x24, #0x20
eor	x14, x13, x10, ror #43
add	x21, x14, x17
eor	x27, x24, x23, ror #51
add	x28, x21, x27
eor	x22, x21, x14, ror #48
eor	x6, x28, x27, ror #47
ror	x4, x28, #0x20
add	x26, x22, x25
eor	x5, x26, x7
eor	x3, x26, x22, ror #43
cbnz	w2, 1b
subs x20,x20,#1
b.ne 9b
ldp x27,x28,[sp],#16
ldp x25,x26,[sp],#16
ldp x23,x24,[sp],#16
ldp x21,x22,[sp],#16
ldp x19,x20,[sp],#16
ret
