.text
.p2align 6
.rept 0
nop
.endr
.global cranelift_loop8_0
cranelift_loop8_0:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 0
nop
.endr
.global cranelift_loop4096_0
cranelift_loop4096_0:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 0
nop
.endr
.global cranelift_final_0
cranelift_final_0:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 2
nop
.endr
.global cranelift_loop8_2
cranelift_loop8_2:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 2
nop
.endr
.global cranelift_loop4096_2
cranelift_loop4096_2:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 2
nop
.endr
.global cranelift_final_2
cranelift_final_2:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 4
nop
.endr
.global cranelift_loop8_4
cranelift_loop8_4:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 4
nop
.endr
.global cranelift_loop4096_4
cranelift_loop4096_4:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 4
nop
.endr
.global cranelift_final_4
cranelift_final_4:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 6
nop
.endr
.global cranelift_loop8_6
cranelift_loop8_6:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 6
nop
.endr
.global cranelift_loop4096_6
cranelift_loop4096_6:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 6
nop
.endr
.global cranelift_final_6
cranelift_final_6:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 8
nop
.endr
.global cranelift_loop8_8
cranelift_loop8_8:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 8
nop
.endr
.global cranelift_loop4096_8
cranelift_loop4096_8:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 8
nop
.endr
.global cranelift_final_8
cranelift_final_8:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 10
nop
.endr
.global cranelift_loop8_10
cranelift_loop8_10:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 10
nop
.endr
.global cranelift_loop4096_10
cranelift_loop4096_10:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 10
nop
.endr
.global cranelift_final_10
cranelift_final_10:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 12
nop
.endr
.global cranelift_loop8_12
cranelift_loop8_12:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 12
nop
.endr
.global cranelift_loop4096_12
cranelift_loop4096_12:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 12
nop
.endr
.global cranelift_final_12
cranelift_final_12:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 14
nop
.endr
.global cranelift_loop8_14
cranelift_loop8_14:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
mov w8,#64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 14
nop
.endr
.global cranelift_loop4096_14
cranelift_loop4096_14:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 14
nop
.endr
.global cranelift_final_14
cranelift_final_14:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
mov x9,#694
mov x10,#771
mov x11,#848
mov x12,#925
mov x13,#1002
mov x14,#1079
mov x15,#1156
mov x16,#1233
mov x17,#1310
mov x0,x19
mov w4,#0
9:
mov x6,x1
mov x3,x1
mov x7,x1
mov x2,x1
eor	x5, x6, x3
add	x3, x5, x7
eor	x5, x3, x5, ror #48
add	x7, x2, x1
ror	x2, x7, #0x20
add	x2, x5, x2
eor	x5, x2, x5, ror #43
eor	x7, x7, x1, ror #51
add	x8, x3, x7
ror	x1, x8, #0x20
add	x3, x5, x1
eor	x1, x3, x5, ror #48
eor	x5, x8, x7, ror #47
add	x7, x2, x5
ror	x2, x7, #0x20
add	x2, x1, x2
eor	x8, x2, x6
eor	x5, x7, x5, ror #51
add	x6, x3, x5
eor	x5, x6, x5, ror #47
add	x3, x8, x5
eor	x5, x3, x5, ror #51
mov	x7, #0xee
eor	x6, x7, x6, ror #32
eor	x2, x2, x1, ror #43
add	x6, x6, x2
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x7, x3, #0x20
eor	x3, x6, x2, ror #48
add	x6, x7, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x3, x6, x3, ror #43
add	x6, x1, x3
add	x1, x5, x6
eor	x5, x1, x5, ror #47
ror	x2, x2, #0x20
eor	x3, x6, x3, ror #48
add	x6, x2, x3
add	x2, x5, x6
eor	x5, x2, x5, ror #51
ror	x1, x1, #0x20
eor	x6, x6, x3, ror #43
add	x7, x1, x6
add	x3, x5, x7
eor	x1, x3, x5, ror #47
ror	x2, x2, #0x20
eor	x5, x7, x6, ror #48
add	x2, x2, x5
eor	x6, x1, x2
ror	x3, x3, #0x20
eor	x6, x6, x3
eor	x5, x2, x5, ror #43
eor	x6, x6, x5
str	x6, [x0, w4, uxtw]
mov	x6, #0xdd
eor	x6, x1, x6
add	x7, x6, x2
ror	x2, x7, #0x20
add	x3, x3, x5
eor	x5, x3, x5, ror #48
add	x2, x2, x5
eor	x5, x2, x5, ror #43
extr	x1, x6, x1, #0x33
eor	x6, x1, x7
add	x7, x6, x3
ror	x1, x7, #0x20
add	x1, x1, x5
eor	x3, x1, x5, ror #48
eor	x5, x7, x6, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x6, x5, x2
ror	x2, x6, #0x20
add	x2, x2, x3
eor	x3, x2, x3, ror #43
eor	x5, x6, x5, ror #51
add	x6, x5, x1
ror	x1, x6, #0x20
add	x1, x1, x3
eor	x3, x1, x3, ror #48
eor	x5, x6, x5, ror #47
add	x2, x5, x2
eor	x2, x2, x5, ror #51
ror	x5, x2, #0x2f
eor	x3, x5, x3, ror #43
add	x1, x2, x1
eor	x2, x3, x1, ror #32
eor	x1, x2, x1
add	w2, w4, #0x8
str	x1, [x0, w2, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 0
nop
.endr
.global llvm_loop8_0
llvm_loop8_0:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 0
nop
.endr
.global llvm_loop4096_0
llvm_loop4096_0:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 0
nop
.endr
.global llvm_final_0
llvm_final_0:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 2
nop
.endr
.global llvm_loop8_2
llvm_loop8_2:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 2
nop
.endr
.global llvm_loop4096_2
llvm_loop4096_2:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 2
nop
.endr
.global llvm_final_2
llvm_final_2:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 4
nop
.endr
.global llvm_loop8_4
llvm_loop8_4:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 4
nop
.endr
.global llvm_loop4096_4
llvm_loop4096_4:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 4
nop
.endr
.global llvm_final_4
llvm_final_4:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 6
nop
.endr
.global llvm_loop8_6
llvm_loop8_6:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 6
nop
.endr
.global llvm_loop4096_6
llvm_loop4096_6:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 6
nop
.endr
.global llvm_final_6
llvm_final_6:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 8
nop
.endr
.global llvm_loop8_8
llvm_loop8_8:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 8
nop
.endr
.global llvm_loop4096_8
llvm_loop4096_8:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 8
nop
.endr
.global llvm_final_8
llvm_final_8:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 10
nop
.endr
.global llvm_loop8_10
llvm_loop8_10:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 10
nop
.endr
.global llvm_loop4096_10
llvm_loop4096_10:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 10
nop
.endr
.global llvm_final_10
llvm_final_10:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 12
nop
.endr
.global llvm_loop8_12
llvm_loop8_12:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 12
nop
.endr
.global llvm_loop4096_12
llvm_loop4096_12:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 12
nop
.endr
.global llvm_final_12
llvm_final_12:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 14
nop
.endr
.global llvm_loop8_14
llvm_loop8_14:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w15,#-64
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 14
nop
.endr
.global llvm_loop4096_14
llvm_loop4096_14:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
ldp x19,x20,[sp],#16
ret
.p2align 6
.rept 14
nop
.endr
.global llvm_final_14
llvm_final_14:
stp x19,x20,[sp,#-16]!
mov x19,x0
mov x20,x1
mov x1,#78
mov x2,#155
mov x3,#232
mov x4,#309
mov x5,#386
mov x6,#463
mov x7,#540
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
mov w2,#0
9:
mov x13,x9
mov x12,x9
mov x10,x9
mov x11,x9
eor	x12, x13, x12
add	x10, x10, x9
mov	w0, wzr
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
ror	x11, x10, #0x20
eor	x9, x10, x9, ror #47
eor	x12, x14, x12, ror #43
add	x10, x14, x9
add	x11, x12, x11
ror	x14, x10, #0x20
eor	x9, x10, x9, ror #51
eor	x12, x11, x12, ror #48
add	x10, x11, x9
add	x14, x12, x14
eor	x9, x10, x9, ror #47
eor	x13, x14, x13
eor	x12, x14, x12, ror #43
add	x11, x13, x9
mov	w13, #0xee
eor	x10, x13, x10, ror #32
eor	x9, x11, x9, ror #51
ror	x11, x11, #0x20
add	x10, x10, x12
add	x13, x9, x10
eor	x10, x10, x12, ror #48
add	x11, x11, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
add	x12, x9, x11
add	x11, x13, x10
eor	x9, x12, x9, ror #51
ror	x12, x12, #0x20
eor	x10, x11, x10, ror #48
add	x13, x9, x11
add	x11, x12, x10
eor	x9, x13, x9, ror #47
ror	x13, x13, #0x20
eor	x10, x11, x10, ror #43
eor	x12, x9, x11
eor	x14, x13, x10
add	x13, x13, x10
eor	x12, x12, x14
mov	w14, #0xdd
eor	x10, x13, x10, ror #48
eor	x14, x9, x14
str	x12, [x8, w2, uxtw]
add	w12, w2, #0x8
extr	x9, x14, x9, #0x33
add	x11, x14, x11
ror	x15, x11, #0x20
add	x15, x15, x10
eor	x9, x9, x11
eor	x10, x15, x10, ror #43
add	x11, x9, x13
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x15
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
ror	x14, x11, #0x20
eor	x9, x11, x9, ror #51
add	x14, x14, x10
add	x11, x9, x13
eor	x10, x14, x10, ror #43
ror	x13, x11, #0x20
eor	x9, x11, x9, ror #47
add	x13, x13, x10
add	x11, x9, x14
eor	x10, x13, x10, ror #48
eor	x9, x11, x9, ror #51
ror	x10, x10, #0x2b
eor	x10, x10, x9, ror #47
add	x9, x9, x13
eor	x10, x10, x9, ror #32
eor	x9, x10, x9
str	x9, [x8, w12, uxtw]
subs x20,x20,#1
b.ne 9b
ldp x19,x20,[sp],#16
ret
