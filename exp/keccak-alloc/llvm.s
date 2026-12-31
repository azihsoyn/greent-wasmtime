.text
.p2align 6
.globl _llvm
_llvm:
sub	sp, sp, #0x120
stp	x29, x30, [sp, #0xc0]
str	x28, [sp, #0xd0]
stp	x27, x26, [sp, #0xe0]
stp	x25, x24, [sp, #0xf0]
stp	x23, x22, [sp, #0x100]
stp	x20, x19, [sp, #0x110]
add	x29, sp, #0xc0
mov	x8, sp
ldr	x9, [x0, #0x8]
ldr	x9, [x9, #0x10]
cmp	x8, x9
b.lo 9f
ldr	x8, [x0, #0x38]
add	x13, x8, w2, uxtw
ldr	x8, [x13, #0x40]
stur	x8, [x29, #-0x20]
ldr	x9, [x13, #0x18]
stur	x9, [x29, #-0x38]
eor	x8, x9, x8
ldr	x30, [x13, #0x68]
ldr	x4, [x13, #0x90]
eor	x9, x30, x4
eor	x8, x8, x9
ldr	x9, [x13, #0xb8]
stur	x9, [x29, #-0x40]
eor	x2, x8, x9
ror	x9, x2, #0x3f
mov	w9, w9
ldr	x6, [x13, #0x30]
ldp	x25, x8, [x13, #0x8]
eor	x10, x25, x6
ldp	x20, x26, [x13, #0x58]
ldp	x11, x19, [x13, #0x80]
eor	x12, x20, x11
eor	x10, x10, x12
ldr	x14, [x13, #0xa8]
eor	x0, x10, x14
eor	x1, x0, x9
ldr	x9, [x13, #0xb0]
eor	x10, x1, x9
ubfx	x15, x10, #3, #32
stur	x15, [x29, #-0x48]
ldr	x10, [x13, #0x38]
str	x10, [sp, #0x60]
stur	x8, [x29, #-0x58]
eor	x9, x10, x9
eor	x10, x8, x26
eor	x9, x9, x10
eor	x17, x9, x19
ror	x9, x17, #0x3f
mov	w9, w9
mov	x10, x13
ldr	x5, [x13, #0x28]
ldr	x28, [x13]
eor	x12, x28, x5
ldr	x16, [x13, #0x50]
ldr	x7, [x13, #0x78]
eor	x13, x16, x7
eor	x12, x12, x13
ldp	x13, x3, [x10, #0x98]
eor	x22, x12, x3
eor	x27, x22, x9
eor	x9, x27, x11
ubfx	x8, x9, #19, #32
stur	x8, [x29, #-0x18]
bic	x24, x15, x8
ldr	x12, [x10, #0x48]
ldr	x15, [x10, #0x20]
str	x10, [x29, #0x18]
eor	x23, x15, x12
ldr	x9, [x10, #0x70]
eor	x11, x9, x13
eor	x8, x23, x11
ldr	x23, [x10, #0xc0]
ror	x11, x0, #0x3f
ror	x0, x22, #0x3f
eor	x22, x8, x23
mov	w10, w11
eor	x10, x22, x10
ror	x11, x22, #0x3f
mov	w0, w0
eor	x8, x0, x2
mov	w11, w11
eor	x11, x11, x17
eor	x16, x10, x16
ror	x16, x16, #0x3d
mov	w16, w16
str	x16, [sp, #0x30]
eor	x16, x16, x24
eor	x14, x27, x14
ror	x14, x14, #0x3e
mov	w0, w14
eor	x14, x10, x7
ubfx	x22, x14, #23, #32
eor	x9, x9, x8
ubfx	x24, x9, #25, #32
bic	x9, x0, x22
eor	x17, x9, x24
stp	x17, x16, [x29, #-0x30]
eor	x9, x11, x30
ror	x9, x9, #0x27
eor	x14, x10, x3
ror	x14, x14, #0x2e
mov	w2, w9
mov	w30, w14
eor	x9, x13, x8
ror	x9, x9, #0x38
mov	w9, w9
str	x9, [sp, #0x50]
bic	x9, x30, x9
eor	x14, x2, x9
mov	x3, x2
stur	x14, [x29, #-0x10]
eor	x9, x23, x8
ror	x9, x9, #0x32
mov	w13, w9
eor	x9, x11, x4
ror	x9, x9, #0x2b
mov	w23, w9
eor	x9, x26, x1
ubfx	x26, x9, #21, #32
bic	x9, x13, x23
eor	x2, x9, x26
stur	x2, [x29, #-0x50]
eor	x9, x17, x16
eor	x14, x14, x2
eor	x9, x9, x14
str	x9, [sp, #0x58]
eor	x4, x8, x12
eor	x14, x8, x15
eor	x15, x10, x5
eor	x12, x10, x28
eor	x8, x27, x20
eor	x16, x27, x6
eor	x6, x27, x25
ldp	x10, x9, [x29, #-0x40]
eor	x28, x11, x10
eor	x10, x11, x9
ldur	x9, [x29, #-0x20]
eor	x25, x11, x9
eor	x9, x19, x1
str	x9, [sp, #0x38]
ldr	x9, [sp, #0x60]
eor	x11, x9, x1
ldur	x9, [x29, #-0x58]
eor	x17, x9, x1
ror	x8, x8, #0x36
mov	w2, w8
ror	x10, x10, #0x24
mov	w9, w10
ror	x10, x4, #0x2c
mov	w10, w10
ldr	x7, [sp, #0x30]
bic	x1, x7, x10
eor	x20, x9, x1
str	x20, [sp, #0x28]
ubfx	x4, x15, #28, #32
ror	x14, x14, #0x25
mov	w15, w14
bic	x14, x2, x4
eor	x1, x14, x15
stur	x1, [x29, #-0x38]
ubfx	x5, x16, #20, #32
bic	x14, x26, x5
eor	x14, x14, x12
eor	x8, x14, #0x1
str	x8, [sp, #0x40]
ror	x11, x11, #0x3a
mov	w19, w11
ror	x11, x6, #0x3f
mov	w11, w11
bic	x14, x3, x19
mov	x27, x3
eor	x16, x14, x11
stur	x16, [x29, #-0x40]
eor	x14, x1, x8
eor	x16, x20, x16
eor	x8, x14, x16
stur	x8, [x29, #-0x20]
ubfx	x1, x28, #8, #32
bic	x14, x19, x11
eor	x3, x30, x14
stur	x3, [x29, #-0x58]
bic	x14, x5, x12
eor	x6, x14, x13
bic	x14, x4, x15
eor	x8, x1, x14
str	x8, [sp, #0x60]
bic	x14, x10, x9
ldur	x16, [x29, #-0x48]
eor	x20, x14, x16
eor	x14, x3, x6
eor	x28, x8, x20
eor	x14, x14, x28
bic	x8, x9, x16
bic	x12, x12, x13
bic	x30, x11, x30
ubfx	x11, x25, #9, #32
ubfx	x13, x17, #2, #32
bic	x17, x24, x11
eor	x3, x17, x13
bic	x24, x22, x24
eor	x28, x11, x24
bic	x11, x11, x13
eor	x25, x11, x0
bic	x11, x13, x0
eor	x17, x22, x11
ldur	x16, [x29, #-0x18]
eor	x13, x8, x16
eor	x22, x23, x12
ldr	x8, [sp, #0x50]
eor	x9, x30, x8
str	x9, [sp, #0x48]
eor	x9, x9, x17
eor	x12, x22, x13
eor	x11, x9, x12
ldr	x9, [sp, #0x38]
ror	x12, x9, #0x31
mov	w12, w12
bic	x15, x15, x1
bic	x0, x1, x12
eor	x0, x0, x2
str	x0, [sp, #0x38]
eor	x30, x15, x12
bic	x9, x12, x2
eor	x24, x4, x9
bic	x9, x16, x7
eor	x15, x9, x10
bic	x9, x23, x26
eor	x1, x9, x5
eor	x9, x15, x24
eor	x10, x28, x1
eor	x9, x9, x10
bic	x10, x8, x27
eor	x5, x10, x19
ldr	x8, [sp, #0x58]
eor	x10, x8, x0
eor	x14, x14, x25
eor	x0, x11, x30
ror	x8, x0, #0x3f
mov	w8, w8
eor	x9, x9, x5
eor	x26, x8, x9
lsl	w8, w9, #1
eor	x23, x8, x14
lsl	w8, w14, #1
eor	x16, x8, x10
lsl	w9, w10, #1
ldur	x8, [x29, #-0x20]
eor	x10, x8, x3
eor	x9, x9, x10
eor	x14, x9, x28
ror	x14, x14, #0x3e
ror	x10, x10, #0x3f
mov	w10, w10
eor	x10, x10, x0
mov	w4, w14
eor	x11, x16, x13
lsr	x12, x11, #9
str	x12, [sp, #0x50]
ldur	x8, [x29, #-0x50]
eor	x11, x26, x8
lsr	x28, x11, #2
bic	x11, x12, x28
eor	x12, x11, x4
stur	x12, [x29, #-0x20]
ldr	x8, [sp, #0x28]
eor	x11, x23, x8
eor	x14, x10, x6
ror	x14, x14, #0x25
lsr	x2, x11, #28
str	x2, [sp, #0x58]
mov	w8, w14
str	x8, [sp, #0x30]
eor	x11, x16, x17
lsr	x0, x11, #8
bic	x11, x2, x8
eor	x2, x11, x0
stur	x2, [x29, #-0x48]
eor	x11, x10, x20
ror	x11, x11, #0x2c
eor	x13, x16, x22
ror	x13, x13, #0x24
mov	w6, w11
mov	w19, w13
ldur	x11, [x29, #-0x30]
eor	x11, x26, x11
lsr	x14, x11, #3
bic	x11, x6, x19
eor	x8, x11, x14
stur	x8, [x29, #-0x30]
eor	x11, x9, x15
ubfx	x20, x11, #20, #32
ldr	x11, [sp, #0x40]
eor	x7, x23, x11
eor	x11, x10, x25
ror	x11, x11, #0x32
mov	w27, w11
bic	x11, x20, x7
eor	x13, x11, x27
stur	x13, [x29, #-0x18]
ldur	x11, [x29, #-0x28]
eor	w11, w26, w11
lsl	w22, w11, #6
eor	x11, x9, x1
ror	x11, x11, #0x3f
mov	w25, w11
eor	w11, w23, w3
lsl	w3, w11, #18
bic	x11, x22, x25
eor	x15, x11, x3
stur	x15, [x29, #-0x28]
eor	x11, x13, x12
eor	x11, x11, x2
eor	x12, x8, x15
eor	x8, x11, x12
str	x8, [sp, #0x40]
eor	w11, w16, w30
ldr	x8, [sp, #0x48]
eor	w12, w16, w8
ldur	x8, [x29, #-0x10]
eor	x8, x26, x8
ldr	x13, [sp, #0x38]
eor	w30, w26, w13
eor	x15, x9, x24
eor	x1, x9, x5
ldp	x9, x13, [x29, #-0x40]
eor	w9, w23, w9
eor	x2, x23, x13
ldr	x13, [sp, #0x60]
eor	x24, x10, x13
ldur	x13, [x29, #-0x58]
eor	x26, x10, x13
lsl	w17, w11, #21
lsr	x13, x8, #21
bic	x8, x27, x17
eor	x16, x8, x13
str	x16, [sp, #0x60]
ubfx	x8, x15, #19, #32
lsl	w23, w9, #3
ror	x9, x24, #0x38
bic	x10, x14, x8
eor	x5, x10, x23
mov	w11, w9
lsl	w24, w12, #25
bic	x9, x3, x11
eor	x15, x9, x24
lsl	w9, w30, #15
ror	x10, x1, #0x36
mov	w10, w10
bic	x12, x0, x9
eor	x30, x12, x10
stur	x30, [x29, #-0x10]
lsr	x12, x2, #23
ubfx	x1, x26, #25, #32
bic	x2, x4, x12
eor	x2, x2, x1
str	x2, [sp, #0x48]
eor	x2, x2, x5
eor	x2, x2, x16
eor	x26, x15, x30
eor	x2, x2, x26
ldr	x30, [sp, #0x30]
bic	x26, x30, x0
bic	x16, x7, x27
stur	x16, [x29, #-0x50]
bic	x14, x19, x14
eor	x0, x14, x8
str	x0, [sp, #0x38]
eor	x14, x9, x17
eor	x14, x14, x16
eor	x0, x26, x0
eor	x14, x14, x0
bic	x16, x25, x3
eor	x16, x16, x11
bic	x0, x28, x4
eor	x0, x0, x12
stur	x0, [x29, #-0x58]
eor	x0, x16, x0
eor	x14, x14, x0
bic	x8, x8, x23
eor	x0, x8, x6
bic	x8, x23, x6
eor	x27, x8, x19
bic	x8, x12, x1
ldr	x12, [sp, #0x50]
eor	x19, x8, x12
bic	x8, x1, x12
eor	x1, x8, x28
str	x1, [sp, #0x20]
bic	x8, x17, x13
eor	x28, x8, x20
bic	x8, x13, x20
mov	w12, #0x8082
eor	x12, x7, x12
eor	x12, x12, x8
bic	x8, x11, x24
eor	x4, x8, x22
bic	x8, x24, x22
eor	x11, x8, x25
bic	x8, x9, x10
ldr	x9, [sp, #0x58]
eor	x13, x8, x9
bic	x8, x10, x9
eor	x17, x8, x30
ror	x8, x14, #0x3f
mov	w8, w8
eor	x9, x28, x19
eor	x9, x9, x0
eor	x9, x9, x4
eor	x9, x9, x13
eor	x10, x8, x9
lsl	w8, w9, #1
ldr	x9, [sp, #0x40]
eor	x24, x8, x9
lsl	w8, w9, #1
eor	x3, x8, x2
lsl	w8, w2, #1
eor	x9, x12, x1
eor	x9, x17, x9
eor	x9, x9, x27
eor	x9, x9, x11
eor	x8, x8, x9
ror	x9, x9, #0x3f
mov	w9, w9
eor	x9, x9, x14
eor	w14, w3, w26
lsl	w1, w14, #21
str	x1, [sp, #0x40]
eor	x14, x10, x15
lsr	x15, x14, #21
str	x15, [sp, #0x28]
eor	x14, x8, x0
ubfx	x0, x14, #20, #32
bic	x14, x1, x15
eor	x14, x14, x0
stur	x14, [x29, #-0x40]
eor	x13, x8, x13
ubfx	x23, x13, #19, #32
eor	w11, w24, w11
lsl	w13, w11, #3
str	x13, [sp, #0x50]
ldur	x11, [x29, #-0x30]
eor	x11, x9, x11
ror	x11, x11, #0x2c
mov	w15, w11
str	x15, [sp, #0x10]
bic	x11, x23, x13
eor	x15, x11, x15
str	x15, [sp, #0x58]
ldur	x11, [x29, #-0x48]
eor	x11, x9, x11
ror	x11, x11, #0x38
mov	w26, w11
eor	w11, w3, w16
lsl	w13, w11, #25
stur	x13, [x29, #-0x48]
eor	w11, w10, w5
lsl	w22, w11, #6
bic	x11, x26, x13
eor	x13, x11, x22
stur	x13, [x29, #-0x38]
eor	x11, x14, x15
eor	x11, x11, x13
ldur	x13, [x29, #-0x10]
eor	w13, w10, w13
lsl	w6, w13, #15
eor	x14, x8, x4
ror	x14, x14, #0x36
mov	w25, w14
eor	x14, x24, x27
lsr	x27, x14, #28
bic	x14, x6, x25
eor	x15, x14, x27
stur	x15, [x29, #-0x30]
eor	x14, x24, x17
lsr	x1, x14, #23
ldur	x13, [x29, #-0x28]
eor	x14, x9, x13
ubfx	x20, x14, #25, #32
ldr	x13, [sp, #0x38]
eor	x14, x3, x13
lsr	x7, x14, #9
bic	x14, x1, x20
eor	x13, x14, x7
stur	x13, [x29, #-0x10]
eor	x14, x13, x15
eor	x11, x11, x14
stur	x11, [x29, #-0x28]
ldr	x11, [sp, #0x48]
eor	x11, x10, x11
ldr	x13, [sp, #0x60]
eor	x14, x10, x13
eor	x2, x8, x19
eor	x4, x8, x28
eor	x30, x24, x12
ldr	x8, [sp, #0x20]
eor	w13, w24, w8
ldp	x10, x8, [x29, #-0x20]
eor	x24, x9, x10
eor	x28, x9, x8
ldp	x9, x8, [x29, #-0x58]
eor	x8, x3, x8
ror	x8, x8, #0x24
eor	x3, x3, x9
mov	w17, w8
lsr	x15, x11, #3
ror	x9, x2, #0x3e
ldr	x5, [sp, #0x10]
bic	x11, x5, x17
eor	x12, x11, x15
str	x12, [sp, #0x18]
mov	w16, w9
lsr	x2, x14, #2
ror	x14, x24, #0x32
bic	x24, x7, x2
eor	x8, x24, x16
stur	x8, [x29, #-0x50]
mov	w11, w14
bic	x14, x0, x30
eor	x10, x14, x11
stur	x10, [x29, #-0x20]
eor	x14, x8, x10
eor	x14, x12, x14
ror	x4, x4, #0x3f
mov	w4, w4
lsl	w19, w13, #18
bic	x13, x22, x4
eor	x8, x13, x19
str	x8, [sp, #0x30]
ror	x13, x28, #0x25
mov	w28, w13
lsr	x10, x3, #8
bic	x13, x27, x28
eor	x13, x13, x10
stur	x13, [x29, #-0x18]
eor	x13, x13, x8
eor	x14, x14, x13
ldr	x12, [sp, #0x28]
bic	x13, x12, x0
mov	w3, #0x88
mov	x0, #0x8002
movk	x0, #0x8000, lsl #48
orr	x0, x0, x3
eor	x0, x30, x0
eor	x13, x0, x13
bic	x0, x17, x15
eor	x8, x0, x23
str	x8, [sp, #0x20]
bic	x0, x30, x11
ldr	x9, [sp, #0x40]
eor	x3, x9, x6
eor	x3, x0, x3
bic	x24, x28, x10
eor	x30, x24, x8
bic	x24, x28, x10
str	x24, [sp, #0x60]
eor	x3, x3, x30
bic	x30, x4, x19
eor	x30, x30, x26
bic	x24, x2, x16
eor	x8, x24, x1
str	x8, [sp, #0x38]
eor	x24, x30, x8
eor	x3, x3, x24
bic	x24, x19, x26
bic	x9, x11, x9
eor	x19, x9, x12
bic	x9, x15, x23
bic	x8, x10, x6
bic	x11, x16, x1
ldur	x12, [x29, #-0x48]
eor	x1, x24, x12
ldr	x16, [sp, #0x50]
eor	x10, x9, x16
eor	x24, x11, x20
eor	x9, x19, x10
eor	x11, x1, x24
eor	x9, x9, x11
bic	x11, x16, x5
eor	x16, x11, x17
bic	x11, x12, x22
eor	x12, x11, x4
eor	x11, x8, x25
bic	x8, x25, x27
eor	x15, x8, x28
bic	x8, x20, x7
eor	x6, x8, x2
eor	x8, x13, x15
mov	x7, x15
eor	x8, x8, x16
ror	x15, x3, #0x3f
eor	x17, x6, x12
eor	x8, x8, x17
mov	w15, w15
ldur	x17, [x29, #-0x28]
eor	x27, x15, x17
lsl	w15, w17, #1
eor	x26, x15, x14
eor	x22, x26, x13
eor	x13, x27, x1
lsr	x17, x13, #21
eor	x13, x9, x11
lsl	w9, w13, #1
eor	x9, x9, x8
ldr	x15, [sp, #0x58]
eor	x15, x9, x15
ubfx	x1, x15, #20, #32
stp	x1, x17, [sp, #0x40]
mov	x15, #-0x7fffffff80000000
movk	x15, #0x8081
sub	x15, x15, #0x81
eor	x15, x22, x15
bic	x17, x17, x1
eor	x1, x15, x17
stur	x1, [x29, #-0x58]
ror	x8, x8, #0x3f
mov	w8, w8
eor	x8, x8, x3
lsl	w14, w14, #1
eor	x14, x14, x13
eor	w12, w26, w12
lsl	w13, w12, #3
str	x13, [sp, #0x28]
ldr	x12, [sp, #0x18]
eor	x12, x8, x12
ror	x12, x12, #0x2c
mov	w5, w12
eor	x12, x14, x0
ror	x12, x12, #0x24
mov	w12, w12
bic	x13, x13, x5
eor	x0, x13, x12
stur	x0, [x29, #-0x48]
eor	w13, w14, w30
lsl	w15, w13, #25
str	x15, [sp, #0x10]
eor	w10, w27, w10
ldur	x13, [x29, #-0x40]
eor	x13, x9, x13
ror	x13, x13, #0x3f
lsl	w20, w10, #6
mov	w28, w13
ldur	x10, [x29, #-0x38]
eor	x10, x9, x10
ror	x10, x10, #0x36
bic	x13, x15, x20
eor	x15, x13, x28
mov	w25, w10
eor	x10, x26, x16
ldur	x13, [x29, #-0x20]
eor	x13, x8, x13
ror	x13, x13, #0x25
lsr	x30, x10, #28
mov	w2, w13
bic	x10, x25, x30
eor	x17, x10, x2
stp	x15, x17, [x29, #-0x28]
ldr	x10, [sp, #0x30]
eor	x10, x8, x10
ubfx	x23, x10, #25, #32
ldr	x10, [sp, #0x20]
eor	x10, x14, x10
lsr	x4, x10, #9
eor	x10, x27, x19
lsr	x10, x10, #2
bic	x13, x23, x4
eor	x3, x13, x10
stur	x3, [x29, #-0x38]
eor	x13, x1, x17
eor	x13, x13, x0
eor	x17, x3, x15
eor	x13, x13, x17
str	x13, [sp, #0x20]
eor	w11, w27, w11
eor	x13, x27, x24
ldr	x15, [sp, #0x38]
eor	x17, x14, x15
ldr	x15, [sp, #0x60]
eor	w1, w14, w15
lsr	x17, x17, #8
lsl	w27, w11, #15
lsr	x16, x13, #3
ldur	x11, [x29, #-0x30]
eor	x11, x9, x11
ubfx	x0, x11, #19, #32
bic	x11, x12, x16
eor	x15, x11, x0
stur	x15, [x29, #-0x40]
ldur	x11, [x29, #-0x50]
eor	x11, x8, x11
ror	x11, x11, #0x32
mov	w14, w11
lsl	w1, w1, #21
bic	x19, x22, x14
eor	x11, x1, x27
eor	x11, x19, x11
bic	x13, x2, x17
eor	x3, x13, x15
bic	x13, x2, x17
stur	x13, [x29, #-0x30]
eor	x11, x11, x3
ldur	x15, [x29, #-0x18]
eor	x15, x8, x15
ldur	x8, [x29, #-0x10]
eor	x9, x9, x8
eor	w3, w26, w6
eor	x26, x26, x7
lsl	w8, w3, #18
ror	x15, x15, #0x38
mov	w24, w15
bic	x15, x28, x8
eor	x3, x15, x24
str	x3, [sp, #0x58]
ror	x9, x9, #0x3e
mov	w6, w9
lsr	x13, x26, #23
bic	x15, x10, x6
eor	x9, x15, x13
str	x9, [sp, #0x38]
eor	x15, x3, x9
eor	x15, x11, x15
bic	x11, x5, x12
eor	x11, x11, x16
bic	x10, x4, x10
eor	x7, x10, x6
ldr	x9, [sp, #0x40]
bic	x10, x9, x22
eor	x10, x10, x14
str	x10, [sp, #0x18]
eor	x10, x7, x10
eor	x10, x11, x10
bic	x12, x20, x28
eor	x3, x12, x8
str	x3, [sp, #0x60]
bic	x12, x30, x2
eor	x12, x12, x17
str	x12, [sp, #0x50]
eor	x12, x12, x3
eor	x22, x10, x12
bic	x10, x14, x1
ldr	x2, [sp, #0x48]
eor	x14, x10, x2
bic	x10, x16, x0
ldr	x16, [sp, #0x28]
eor	x26, x10, x16
bic	x8, x8, x24
ldr	x28, [sp, #0x10]
eor	x12, x8, x28
str	x12, [sp, #0x30]
bic	x8, x6, x13
eor	x10, x8, x23
eor	x8, x14, x26
eor	x12, x12, x10
eor	x8, x8, x12
bic	x12, x1, x2
eor	x3, x12, x9
bic	x12, x0, x16
eor	x2, x12, x5
bic	x12, x24, x28
eor	x24, x12, x20
bic	x12, x17, x27
eor	x6, x12, x25
bic	x12, x27, x25
eor	x0, x12, x30
bic	x9, x13, x23
eor	x9, x9, x4
eor	x12, x3, x2
eor	x12, x12, x24
eor	x17, x9, x0
eor	x17, x12, x17
ldr	x13, [sp, #0x20]
ror	x12, x13, #0x3f
mov	w12, w12
eor	x12, x12, x15
eor	x11, x12, x11
ror	x11, x11, #0x2c
eor	x1, x8, x6
lsl	w8, w22, #1
eor	x8, x8, x1
lsl	w1, w1, #1
eor	x1, x1, x13
ror	x15, x15, #0x3f
mov	w15, w15
eor	x30, x15, x17
lsl	w15, w17, #1
eor	x16, x15, x22
mov	w13, w11
str	x13, [sp, #0x40]
eor	x11, x8, x19
ror	x11, x11, #0x24
mov	w11, w11
str	x11, [sp, #0x28]
eor	x10, x30, x10
lsr	x27, x10, #3
eor	x9, x1, x9
ror	x9, x9, #0x3e
bic	x10, x13, x11
eor	x11, x10, x27
stur	x11, [x29, #-0x50]
mov	w23, w9
ldur	x9, [x29, #-0x40]
eor	x9, x8, x9
lsr	x28, x9, #9
eor	x9, x30, x14
lsr	x19, x9, #2
bic	x9, x28, x19
eor	x10, x9, x23
eor	x9, x1, x2
ubfx	x22, x9, #20, #32
ldur	x9, [x29, #-0x58]
eor	x20, x16, x9
eor	x9, x12, x7
ror	x9, x9, #0x32
mov	w17, w9
bic	x9, x22, x20
eor	x9, x9, x17
stp	x10, x9, [x29, #-0x18]
eor	x9, x10, x9
eor	x14, x11, x9
eor	w9, w30, w26
lsl	w25, w9, #6
eor	x9, x1, x3
ror	x9, x9, #0x3f
mov	w26, w9
ldur	x9, [x29, #-0x38]
eor	w9, w16, w9
lsl	w15, w9, #18
bic	x11, x25, x26
eor	x9, x11, x15
stur	x9, [x29, #-0x40]
ldur	x10, [x29, #-0x48]
eor	x11, x16, x10
lsr	x11, x11, #28
ldr	x10, [sp, #0x18]
eor	x13, x12, x10
ror	x13, x13, #0x25
mov	w13, w13
ldr	x10, [sp, #0x38]
eor	x2, x8, x10
lsr	x2, x2, #8
bic	x3, x11, x13
eor	x10, x3, x2
stur	x10, [x29, #-0x38]
eor	x3, x10, x9
eor	x9, x14, x3
str	x9, [sp, #0x38]
ldur	x9, [x29, #-0x30]
eor	w14, w8, w9
ldr	x9, [sp, #0x58]
eor	w10, w8, w9
ldr	x8, [sp, #0x30]
eor	x3, x30, x8
eor	w4, w30, w6
eor	x0, x1, x0
eor	x5, x1, x24
ldur	x8, [x29, #-0x28]
eor	w6, w16, w8
ldur	x8, [x29, #-0x20]
eor	x30, x16, x8
ldr	x8, [sp, #0x50]
eor	x24, x12, x8
ldr	x8, [sp, #0x60]
eor	x9, x12, x8
lsl	w16, w14, #21
lsr	x1, x3, #21
bic	x12, x17, x16
eor	x3, x12, x1
str	x3, [sp, #0x60]
ubfx	x8, x0, #19, #32
lsl	w0, w6, #3
ror	x12, x24, #0x38
bic	x14, x27, x8
eor	x7, x14, x0
stur	x7, [x29, #-0x28]
mov	w14, w12
lsl	w24, w10, #25
bic	x10, x15, x14
eor	x6, x10, x24
lsr	x30, x30, #23
ubfx	x12, x9, #25, #32
bic	x10, x23, x30
eor	x9, x10, x12
str	x9, [sp, #0x58]
eor	x10, x3, x7
eor	x3, x6, x9
eor	x9, x10, x3
stur	x9, [x29, #-0x30]
lsl	w10, w4, #15
ldr	x7, [sp, #0x28]
bic	x3, x7, x27
eor	x9, x3, x8
stur	x9, [x29, #-0x20]
bic	x3, x20, x17
stur	x3, [x29, #-0x48]
eor	x17, x16, x10
eor	x3, x3, x17
bic	x17, x13, x2
eor	x4, x17, x9
eor	x3, x3, x4
bic	x15, x26, x15
eor	x27, x15, x14
bic	x15, x19, x23
eor	x15, x15, x30
stur	x15, [x29, #-0x58]
eor	x15, x27, x15
eor	x3, x3, x15
bic	x15, x2, x10
ror	x2, x5, #0x36
mov	w5, w2
bic	x16, x16, x1
eor	x16, x16, x22
str	x16, [sp, #0x48]
bic	x8, x8, x0
ldr	x9, [sp, #0x40]
eor	x2, x8, x9
bic	x8, x14, x24
eor	x4, x8, x25
eor	x8, x16, x2
eor	x8, x8, x4
bic	x10, x10, x5
eor	x10, x10, x11
bic	x14, x30, x12
eor	x30, x14, x28
eor	x14, x30, x10
eor	x8, x8, x14
bic	x14, x1, x22
mov	w16, #0x808b
eor	x16, x20, x16
eor	x23, x16, x14
bic	x14, x0, x9
eor	x16, x14, x7
bic	x14, x24, x25
eor	x14, x14, x26
eor	x25, x15, x5
bic	x11, x5, x11
eor	x13, x11, x13
bic	x9, x12, x28
eor	x0, x9, x19
eor	x9, x23, x13
eor	x9, x9, x16
eor	x11, x0, x14
eor	x11, x9, x11
ror	x9, x3, #0x3f
mov	w9, w9
eor	x20, x9, x8
lsl	w8, w8, #1
ldr	x12, [sp, #0x38]
eor	x9, x8, x12
lsl	w8, w12, #1
ldur	x12, [x29, #-0x30]
eor	x1, x12, x25
eor	x15, x8, x1
lsl	w8, w1, #1
eor	x8, x8, x11
ror	x11, x11, #0x3f
mov	w11, w11
eor	x11, x11, x3
eor	w17, w15, w17
lsl	w17, w17, #21
str	x17, [sp, #0x40]
eor	x12, x20, x6
lsr	x1, x12, #21
str	x1, [sp, #0x20]
eor	x12, x8, x2
ubfx	x22, x12, #20, #32
bic	x12, x17, x1
eor	x12, x12, x22
stur	x12, [x29, #-0x30]
eor	x10, x8, x10
ubfx	x17, x10, #19, #32
str	x17, [sp, #0x18]
eor	w10, w9, w14
lsl	w14, w10, #3
str	x14, [sp, #0x50]
ldur	x10, [x29, #-0x50]
eor	x10, x11, x10
ror	x10, x10, #0x2c
mov	w6, w10
bic	x10, x17, x14
eor	x17, x10, x6
stur	x17, [x29, #-0x50]
ldur	x10, [x29, #-0x38]
eor	x10, x11, x10
ror	x10, x10, #0x38
mov	w26, w10
eor	w10, w15, w27
lsl	w14, w10, #25
str	x14, [sp, #0x38]
ldur	x10, [x29, #-0x28]
eor	w10, w20, w10
lsl	w7, w10, #6
bic	x10, x26, x14
eor	x14, x10, x7
stur	x14, [x29, #-0x28]
eor	x10, x12, x17
eor	x10, x10, x14
eor	w12, w20, w25
lsl	w27, w12, #15
eor	x12, x8, x4
ror	x12, x12, #0x36
mov	w25, w12
eor	x12, x9, x16
lsr	x28, x12, #28
bic	x12, x27, x25
eor	x14, x12, x28
eor	x12, x9, x13
lsr	x1, x12, #23
ldur	x12, [x29, #-0x40]
eor	x12, x11, x12
ubfx	x24, x12, #25, #32
ldur	x12, [x29, #-0x20]
eor	x12, x15, x12
lsr	x19, x12, #9
bic	x12, x1, x24
eor	x12, x12, x19
stur	x12, [x29, #-0x20]
eor	x12, x12, x14
eor	x10, x10, x12
stp	x10, x14, [x29, #-0x40]
ldp	x10, x12, [sp, #0x58]
eor	x10, x20, x10
eor	x12, x20, x12
eor	x2, x8, x30
ldr	x13, [sp, #0x48]
eor	x20, x8, x13
eor	x4, x9, x23
eor	w17, w9, w0
ldur	x8, [x29, #-0x18]
eor	x0, x11, x8
ldur	x8, [x29, #-0x10]
eor	x30, x11, x8
ldur	x8, [x29, #-0x48]
eor	x8, x15, x8
ror	x8, x8, #0x24
ldur	x9, [x29, #-0x58]
eor	x16, x15, x9
mov	w3, w8
lsr	x14, x10, #3
ror	x10, x2, #0x3e
bic	x15, x6, x3
eor	x9, x15, x14
str	x9, [sp, #0x8]
mov	w15, w10
lsr	x5, x12, #2
ror	x12, x0, #0x32
bic	x0, x19, x5
eor	x8, x0, x15
stur	x8, [x29, #-0x18]
mov	w13, w12
bic	x10, x22, x4
eor	x10, x10, x13
stur	x10, [x29, #-0x48]
eor	x10, x8, x10
eor	x12, x9, x10
ror	x10, x20, #0x3f
mov	w23, w10
lsl	w17, w17, #18
bic	x10, x7, x23
eor	x8, x10, x17
str	x8, [sp, #0x28]
ror	x10, x30, #0x25
mov	w2, w10
lsr	x11, x16, #8
bic	x16, x28, x2
eor	x16, x16, x11
stur	x16, [x29, #-0x10]
eor	x16, x16, x8
eor	x16, x12, x16
ldp	x10, x30, [sp, #0x18]
bic	x12, x30, x22
mov	w0, #-0x7fffffff
eor	x0, x4, x0
eor	x12, x0, x12
bic	x0, x3, x14
eor	x8, x0, x10
str	x8, [sp, #0x10]
bic	x0, x4, x13
ldr	x9, [sp, #0x40]
eor	x4, x9, x27
eor	x4, x0, x4
bic	x20, x2, x11
eor	x20, x20, x8
bic	x22, x2, x11
str	x22, [sp, #0x60]
eor	x4, x4, x20
bic	x20, x23, x17
eor	x20, x20, x26
bic	x22, x5, x15
eor	x8, x22, x1
str	x8, [sp, #0x30]
eor	x22, x20, x8
eor	x4, x4, x22
bic	x17, x17, x26
bic	x9, x13, x9
eor	x22, x9, x30
bic	x9, x14, x10
bic	x8, x11, x27
bic	x11, x15, x1
ldr	x10, [sp, #0x38]
eor	x1, x17, x10
ldr	x17, [sp, #0x50]
eor	x26, x9, x17
eor	x15, x11, x24
eor	x9, x22, x26
eor	x11, x1, x15
eor	x9, x9, x11
bic	x11, x17, x6
eor	x17, x11, x3
bic	x11, x10, x7
eor	x7, x11, x23
eor	x11, x8, x25
bic	x8, x25, x28
eor	x10, x8, x2
str	x10, [sp, #0x58]
bic	x8, x24, x19
eor	x5, x8, x5
eor	x8, x12, x10
eor	x8, x8, x17
eor	x10, x5, x7
eor	x8, x8, x10
ror	x10, x4, #0x3f
mov	w10, w10
ldur	x13, [x29, #-0x40]
eor	x10, x10, x13
lsl	w14, w13, #1
eor	x24, x14, x16
eor	x3, x24, x12
eor	x12, x10, x1
lsr	x1, x12, #21
str	x1, [sp, #0x48]
eor	x12, x9, x11
lsl	w9, w12, #1
eor	x14, x9, x8
ldur	x9, [x29, #-0x50]
eor	x9, x14, x9
ubfx	x9, x9, #20, #32
str	x9, [sp, #0x40]
bic	x9, x1, x9
mov	x1, #-0x7fffffff80000000
movk	x1, #0x8081
eor	x1, x3, x1
eor	x1, x1, x9
stur	x1, [x29, #-0x58]
ror	x8, x8, #0x3f
mov	w8, w8
eor	x9, x8, x4
lsl	w8, w16, #1
eor	x6, x8, x12
eor	w8, w24, w7
ldr	x12, [sp, #0x8]
eor	x12, x9, x12
ror	x12, x12, #0x2c
lsl	w28, w8, #3
mov	w30, w12
eor	x8, x6, x0
ror	x8, x8, #0x24
mov	w2, w8
bic	x8, x28, x30
eor	x16, x8, x2
stur	x16, [x29, #-0x40]
eor	w8, w6, w20
lsl	w23, w8, #25
eor	w8, w10, w26
lsl	w27, w8, #6
ldur	x8, [x29, #-0x30]
eor	x8, x14, x8
ror	x8, x8, #0x3f
mov	w0, w8
bic	x8, x23, x27
eor	x12, x8, x0
ldur	x8, [x29, #-0x28]
eor	x8, x14, x8
ror	x8, x8, #0x36
mov	w25, w8
eor	x8, x24, x17
lsr	x26, x8, #28
ldur	x8, [x29, #-0x48]
eor	x8, x9, x8
ror	x8, x8, #0x25
mov	w17, w8
bic	x8, x25, x26
eor	x13, x8, x17
stp	x12, x13, [x29, #-0x30]
ldr	x8, [sp, #0x28]
eor	x8, x9, x8
ubfx	x19, x8, #25, #32
ldr	x8, [sp, #0x10]
eor	x8, x6, x8
lsr	x7, x8, #9
eor	x8, x10, x22
lsr	x20, x8, #2
bic	x8, x19, x7
eor	x4, x8, x20
stur	x4, [x29, #-0x48]
eor	x8, x1, x13
eor	x8, x8, x16
eor	x13, x4, x12
eor	x8, x8, x13
str	x8, [sp, #0x28]
eor	w8, w10, w11
eor	x10, x10, x15
ldr	x11, [sp, #0x30]
eor	x11, x6, x11
ldr	x12, [sp, #0x60]
eor	w1, w6, w12
lsr	x15, x11, #8
lsl	w16, w8, #15
lsr	x4, x10, #3
ldur	x8, [x29, #-0x38]
eor	x8, x14, x8
ubfx	x13, x8, #19, #32
bic	x8, x2, x4
eor	x12, x8, x13
str	x12, [sp, #0x20]
ldur	x8, [x29, #-0x18]
eor	x8, x9, x8
ror	x8, x8, #0x32
mov	w11, w8
lsl	w6, w1, #21
bic	x22, x3, x11
eor	x10, x6, x16
eor	x10, x22, x10
bic	x8, x17, x15
eor	x1, x8, x12
bic	x8, x17, x15
stur	x8, [x29, #-0x50]
eor	x1, x10, x1
ldur	x8, [x29, #-0x10]
eor	x9, x9, x8
ldur	x8, [x29, #-0x20]
eor	x10, x14, x8
eor	w14, w24, w5
ldr	x8, [sp, #0x58]
eor	x5, x24, x8
lsl	w8, w14, #18
ror	x9, x9, #0x38
mov	w9, w9
bic	x14, x0, x8
eor	x24, x14, x9
str	x24, [sp, #0x58]
ror	x10, x10, #0x3e
mov	w12, w10
lsr	x10, x5, #23
bic	x14, x20, x12
eor	x14, x14, x10
str	x14, [sp, #0x38]
eor	x14, x24, x14
eor	x14, x1, x14
bic	x1, x30, x2
eor	x2, x1, x4
bic	x1, x7, x20
eor	x20, x1, x12
ldr	x5, [sp, #0x40]
bic	x1, x5, x3
eor	x24, x1, x11
eor	x1, x20, x24
eor	x1, x2, x1
bic	x0, x27, x0
eor	x0, x0, x8
str	x0, [sp, #0x60]
bic	x17, x26, x17
eor	x17, x17, x15
str	x17, [sp, #0x50]
eor	x17, x17, x0
eor	x0, x1, x17
bic	x11, x11, x6
ldr	x17, [sp, #0x48]
eor	x1, x11, x17
bic	x11, x4, x13
eor	x4, x11, x28
bic	x8, x8, x9
eor	x11, x8, x23
str	x11, [sp, #0x30]
bic	x8, x12, x10
eor	x12, x8, x19
eor	x8, x1, x4
eor	x11, x11, x12
eor	x8, x8, x11
bic	x11, x6, x17
eor	x5, x11, x5
bic	x11, x13, x28
eor	x3, x11, x30
bic	x9, x9, x23
eor	x6, x9, x27
bic	x9, x15, x16
eor	x28, x9, x25
bic	x9, x16, x25
eor	x23, x9, x26
bic	x9, x10, x19
eor	x13, x9, x7
eor	x9, x5, x3
eor	x9, x9, x6
eor	x10, x13, x23
eor	x15, x9, x10
eor	x8, x8, x28
lsl	w9, w0, #1
eor	x10, x9, x8
lsl	w8, w8, #1
ldr	x11, [sp, #0x28]
eor	x9, x8, x11
ror	x8, x11, #0x3f
mov	w8, w8
eor	x11, x8, x14
ror	x8, x14, #0x3f
mov	w8, w8
eor	x17, x8, x15
lsl	w8, w15, #1
eor	x8, x8, x0
eor	x14, x11, x2
ror	x14, x14, #0x2c
eor	x15, x10, x22
ror	x15, x15, #0x24
mov	w14, w14
str	x14, [sp, #0x48]
mov	w16, w15
eor	x12, x17, x12
lsr	x15, x12, #3
bic	x12, x14, x16
mov	x7, x16
eor	x14, x12, x15
stur	x14, [x29, #-0x38]
eor	x12, x9, x13
ror	x12, x12, #0x3e
mov	w16, w12
ldr	x12, [sp, #0x20]
eor	x12, x10, x12
lsr	x13, x12, #9
str	x13, [sp, #0x40]
eor	x12, x17, x1
lsr	x12, x12, #2
str	x12, [sp, #0x20]
bic	x12, x13, x12
eor	x13, x12, x16
stur	x13, [x29, #-0x18]
eor	x12, x9, x3
ubfx	x19, x12, #20, #32
ldur	x12, [x29, #-0x58]
eor	x0, x8, x12
str	x0, [sp, #0x10]
eor	x12, x11, x20
ror	x12, x12, #0x32
mov	w30, w12
bic	x12, x19, x0
eor	x12, x12, x30
stur	x12, [x29, #-0x10]
eor	x12, x13, x12
eor	x1, x14, x12
eor	w12, w17, w4
lsl	w13, w12, #6
str	x13, [sp, #0x18]
eor	x12, x9, x5
ror	x12, x12, #0x3f
mov	w26, w12
ldur	x12, [x29, #-0x48]
eor	w12, w8, w12
lsl	w14, w12, #18
bic	x12, x13, x26
eor	x5, x12, x14
stur	x5, [x29, #-0x20]
ldur	x12, [x29, #-0x40]
eor	x12, x8, x12
lsr	x22, x12, #28
eor	x12, x11, x24
ror	x12, x12, #0x25
mov	w27, w12
ldr	x12, [sp, #0x38]
eor	x12, x10, x12
lsr	x13, x12, #8
bic	x4, x22, x27
eor	x12, x4, x13
stur	x12, [x29, #-0x58]
eor	x4, x12, x5
eor	x12, x1, x4
str	x12, [sp, #0x28]
ldur	x12, [x29, #-0x50]
eor	w1, w10, w12
ldr	x12, [sp, #0x58]
eor	w4, w10, w12
ldr	x10, [sp, #0x30]
eor	x10, x17, x10
eor	w5, w17, w28
eor	x17, x9, x23
eor	x23, x9, x6
ldur	x9, [x29, #-0x30]
eor	w24, w8, w9
ldur	x9, [x29, #-0x28]
eor	x20, x8, x9
ldr	x8, [sp, #0x50]
eor	x25, x11, x8
ldr	x8, [sp, #0x60]
eor	x11, x11, x8
lsl	w28, w1, #21
lsr	x12, x10, #21
bic	x10, x30, x28
eor	x10, x10, x12
stur	x10, [x29, #-0x50]
ubfx	x8, x17, #19, #32
lsl	w3, w24, #3
bic	x17, x15, x8
eor	x0, x17, x3
stur	x0, [x29, #-0x28]
ror	x17, x25, #0x38
mov	w25, w17
lsl	w4, w4, #25
bic	x17, x14, x25
eor	x24, x17, x4
lsr	x9, x20, #23
ubfx	x2, x11, #25, #32
bic	x11, x16, x9
eor	x17, x11, x2
str	x17, [sp, #0x58]
eor	x11, x10, x0
eor	x1, x24, x17
eor	x20, x11, x1
lsl	w11, w5, #15
mov	x6, x7
bic	x15, x7, x15
eor	x10, x15, x8
str	x10, [sp, #0x30]
ldr	x17, [sp, #0x10]
bic	x1, x17, x30
stur	x1, [x29, #-0x40]
eor	x15, x28, x11
eor	x15, x1, x15
bic	x7, x27, x13
eor	x5, x7, x10
eor	x15, x15, x5
bic	x14, x26, x14
eor	x30, x14, x25
ldr	x0, [sp, #0x20]
bic	x14, x0, x16
eor	x14, x14, x9
stur	x14, [x29, #-0x48]
eor	x14, x30, x14
eor	x1, x15, x14
bic	x15, x13, x11
ror	x13, x23, #0x36
mov	w16, w13
bic	x13, x28, x12
eor	x13, x13, x19
str	x13, [sp, #0x38]
bic	x8, x8, x3
ldr	x14, [sp, #0x48]
eor	x5, x8, x14
bic	x8, x25, x4
ldr	x10, [sp, #0x18]
eor	x25, x8, x10
eor	x8, x13, x5
eor	x28, x8, x25
bic	x11, x11, x16
eor	x13, x11, x22
bic	x9, x9, x2
ldr	x8, [sp, #0x40]
eor	x23, x9, x8
eor	x9, x23, x13
eor	x11, x28, x9
bic	x9, x12, x19
mov	x12, #0x8002
movk	x12, #0x8000, lsl #48
add	x12, x12, #0x7
eor	x12, x17, x12
eor	x28, x12, x9
bic	x9, x3, x14
eor	x19, x9, x6
bic	x9, x4, x10
eor	x3, x9, x26
eor	x12, x15, x16
bic	x9, x16, x22
eor	x4, x9, x27
bic	x9, x2, x8
eor	x2, x9, x0
eor	x9, x28, x4
eor	x9, x9, x19
eor	x10, x2, x3
eor	x14, x9, x10
ror	x9, x1, #0x3f
mov	w9, w9
eor	x17, x9, x11
lsl	w8, w11, #1
ldr	x10, [sp, #0x28]
eor	x9, x8, x10
lsl	w8, w10, #1
eor	x16, x20, x12
eor	x10, x8, x16
lsl	w8, w16, #1
eor	x8, x8, x14
ror	x14, x14, #0x3f
mov	w14, w14
eor	x15, x14, x1
eor	w14, w10, w7
lsl	w11, w14, #21
str	x11, [sp, #0x48]
eor	x14, x17, x24
lsr	x16, x14, #21
str	x16, [sp, #0x28]
eor	x14, x8, x5
ubfx	x5, x14, #20, #32
bic	x16, x11, x16
eor	x14, x16, x5
stur	x14, [x29, #-0x30]
eor	x11, x8, x13
ubfx	x0, x11, #19, #32
str	x0, [sp, #0x20]
eor	w11, w9, w3
lsl	w16, w11, #3
str	x16, [sp, #0x50]
ldur	x11, [x29, #-0x38]
eor	x11, x15, x11
ror	x11, x11, #0x2c
mov	w3, w11
bic	x11, x0, x16
eor	x0, x11, x3
str	x0, [sp, #0x60]
ldur	x11, [x29, #-0x58]
eor	x11, x15, x11
ror	x11, x11, #0x38
mov	w27, w11
eor	w11, w10, w30
lsl	w13, w11, #25
stur	x13, [x29, #-0x58]
ldur	x11, [x29, #-0x28]
eor	w11, w17, w11
lsl	w24, w11, #6
bic	x11, x27, x13
eor	x16, x11, x24
stur	x16, [x29, #-0x28]
eor	x11, x14, x0
eor	x11, x11, x16
eor	w12, w17, w12
lsl	w7, w12, #15
eor	x12, x8, x25
ror	x12, x12, #0x36
mov	w13, w12
str	x13, [sp, #0x40]
eor	x12, x9, x19
lsr	x26, x12, #28
bic	x12, x7, x13
eor	x14, x12, x26
stur	x14, [x29, #-0x38]
eor	x12, x9, x4
lsr	x4, x12, #23
ldur	x12, [x29, #-0x20]
eor	x12, x15, x12
ubfx	x25, x12, #25, #32
ldr	x12, [sp, #0x30]
eor	x12, x10, x12
lsr	x22, x12, #9
bic	x12, x4, x25
eor	x12, x12, x22
stur	x12, [x29, #-0x20]
eor	x12, x12, x14
eor	x11, x11, x12
str	x11, [sp, #0x30]
ldr	x11, [sp, #0x58]
eor	x14, x17, x11
ldur	x11, [x29, #-0x50]
eor	x6, x17, x11
eor	x23, x8, x23
ldr	x11, [sp, #0x38]
eor	x30, x8, x11
eor	x19, x9, x28
eor	w2, w9, w2
ldp	x11, x8, [x29, #-0x18]
eor	x28, x15, x11
eor	x0, x15, x8
ldp	x9, x8, [x29, #-0x48]
eor	x8, x10, x8
eor	x16, x10, x9
ror	x8, x8, #0x24
mov	w1, w8
lsr	x15, x14, #3
bic	x9, x3, x1
eor	x11, x9, x15
ror	x9, x23, #0x3e
mov	w17, w9
lsr	x6, x6, #2
bic	x10, x22, x6
eor	x8, x10, x17
ror	x10, x28, #0x32
mov	w13, w10
bic	x10, x5, x19
eor	x9, x10, x13
stp	x9, x11, [x29, #-0x48]
eor	x10, x8, x9
eor	x14, x11, x10
ror	x10, x30, #0x3f
mov	w23, w10
lsl	w11, w2, #18
bic	x10, x24, x23
eor	x28, x10, x11
ror	x10, x0, #0x25
mov	w0, w10
lsr	x12, x16, #8
bic	x16, x26, x0
eor	x16, x16, x12
stp	x8, x16, [x29, #-0x18]
eor	x16, x16, x28
eor	x20, x14, x16
ldp	x10, x30, [sp, #0x20]
bic	x14, x30, x5
mov	w16, #0x8a
eor	x16, x19, x16
eor	x14, x16, x14
bic	x16, x1, x15
eor	x8, x16, x10
str	x8, [sp, #0x18]
bic	x19, x19, x13
ldr	x9, [sp, #0x48]
eor	x16, x9, x7
eor	x16, x19, x16
bic	x2, x0, x12
eor	x2, x2, x8
bic	x5, x0, x12
stur	x5, [x29, #-0x50]
eor	x2, x16, x2
bic	x16, x23, x11
eor	x16, x16, x27
bic	x5, x6, x17
eor	x8, x5, x4
str	x8, [sp, #0x38]
eor	x5, x16, x8
eor	x2, x2, x5
bic	x27, x11, x27
bic	x11, x13, x9
eor	x5, x11, x30
bic	x11, x15, x10
bic	x9, x12, x7
bic	x12, x17, x4
ldur	x10, [x29, #-0x58]
eor	x8, x27, x10
ldr	x15, [sp, #0x50]
eor	x7, x11, x15
eor	x30, x12, x25
eor	x11, x5, x7
eor	x12, x8, x30
eor	x12, x11, x12
bic	x11, x15, x3
eor	x3, x11, x1
bic	x11, x10, x24
eor	x15, x11, x23
ldr	x10, [sp, #0x40]
eor	x4, x9, x10
bic	x9, x10, x26
eor	x10, x9, x0
bic	x9, x25, x22
eor	x11, x9, x6
stp	x11, x10, [sp, #0x50]
eor	x9, x14, x10
eor	x9, x9, x3
ror	x10, x2, #0x3f
eor	x17, x11, x15
eor	x9, x9, x17
mov	w10, w10
ldr	x11, [sp, #0x30]
eor	x25, x10, x11
lsl	w10, w11, #1
eor	x27, x10, x20
eor	x13, x27, x14
str	x13, [sp, #0x30]
eor	x8, x25, x8
lsr	x11, x8, #21
eor	x8, x12, x4
lsl	w10, w8, #1
eor	x10, x10, x9
ldr	x12, [sp, #0x60]
eor	x12, x10, x12
ubfx	x14, x12, #20, #32
stp	x14, x11, [sp, #0x40]
mov	w12, #0x88
eor	x12, x13, x12
bic	x14, x11, x14
eor	x11, x12, x14
stur	x11, [x29, #-0x58]
ror	x9, x9, #0x3f
mov	w9, w9
eor	x9, x9, x2
lsl	w12, w20, #1
eor	x8, x12, x8
eor	w12, w27, w15
lsl	w14, w12, #3
str	x14, [sp, #0x20]
ldur	x12, [x29, #-0x40]
eor	x12, x9, x12
ror	x12, x12, #0x2c
eor	x13, x8, x19
ror	x13, x13, #0x24
mov	w15, w12
mov	w17, w13
bic	x12, x14, x15
mov	x20, x15
eor	x1, x12, x17
stur	x1, [x29, #-0x40]
eor	w12, w8, w16
lsl	w13, w12, #25
str	x13, [sp, #0x10]
eor	w12, w25, w7
lsl	w24, w12, #6
ldur	x12, [x29, #-0x30]
eor	x12, x10, x12
ror	x12, x12, #0x3f
mov	w16, w12
bic	x12, x13, x24
eor	x14, x12, x16
ldur	x12, [x29, #-0x28]
eor	x12, x10, x12
ror	x12, x12, #0x36
mov	w26, w12
eor	x12, x27, x3
lsr	x23, x12, #28
ldur	x12, [x29, #-0x48]
eor	x12, x9, x12
ror	x12, x12, #0x25
mov	w6, w12
bic	x12, x26, x23
eor	x13, x12, x6
stp	x14, x13, [x29, #-0x30]
eor	x12, x9, x28
ubfx	x28, x12, #25, #32
ldr	x12, [sp, #0x18]
eor	x12, x8, x12
lsr	x22, x12, #9
eor	x12, x25, x5
lsr	x15, x12, #2
bic	x12, x28, x22
eor	x3, x12, x15
stur	x3, [x29, #-0x48]
eor	x12, x11, x13
eor	x12, x12, x1
eor	x13, x3, x14
eor	x11, x12, x13
str	x11, [sp, #0x28]
eor	w12, w25, w4
eor	x13, x25, x30
ldp	x19, x11, [sp, #0x30]
eor	x0, x8, x11
ldur	x11, [x29, #-0x50]
eor	w1, w8, w11
lsr	x30, x0, #8
lsl	w4, w12, #15
lsr	x14, x13, #3
ldur	x8, [x29, #-0x38]
eor	x8, x10, x8
ubfx	x2, x8, #19, #32
bic	x8, x17, x14
eor	x11, x8, x2
str	x11, [sp, #0x18]
ldur	x8, [x29, #-0x18]
eor	x8, x9, x8
ror	x8, x8, #0x32
mov	w12, w8
lsl	w3, w1, #21
bic	x8, x19, x12
eor	x1, x3, x4
eor	x1, x8, x1
bic	x8, x19, x12
stur	x8, [x29, #-0x18]
bic	x8, x6, x30
eor	x5, x8, x11
bic	x8, x6, x30
stur	x8, [x29, #-0x50]
eor	x7, x1, x5
ldur	x8, [x29, #-0x10]
eor	x9, x9, x8
ldur	x8, [x29, #-0x20]
eor	x10, x10, x8
ldr	x8, [sp, #0x50]
eor	w11, w27, w8
ldr	x8, [sp, #0x58]
eor	x5, x27, x8
ror	x9, x9, #0x38
lsl	w8, w11, #18
mov	w13, w9
bic	x11, x16, x8
eor	x9, x11, x13
str	x9, [sp, #0x58]
ror	x10, x10, #0x3e
mov	w1, w10
lsr	x0, x5, #23
bic	x11, x15, x1
eor	x11, x11, x0
str	x11, [sp, #0x38]
eor	x11, x9, x11
eor	x5, x7, x11
mov	x11, x20
bic	x17, x20, x17
eor	x20, x17, x14
bic	x15, x22, x15
eor	x25, x15, x1
ldr	x10, [sp, #0x40]
bic	x15, x10, x19
eor	x27, x15, x12
eor	x15, x25, x27
eor	x15, x20, x15
bic	x16, x24, x16
eor	x17, x16, x8
str	x17, [sp, #0x60]
bic	x16, x23, x6
eor	x16, x16, x30
str	x16, [sp, #0x50]
eor	x16, x16, x17
eor	x17, x15, x16
bic	x12, x12, x3
ldr	x15, [sp, #0x48]
eor	x7, x12, x15
bic	x12, x14, x2
ldr	x14, [sp, #0x20]
eor	x19, x12, x14
bic	x8, x8, x13
ldr	x9, [sp, #0x10]
eor	x12, x8, x9
str	x12, [sp, #0x30]
bic	x8, x1, x0
eor	x6, x8, x28
eor	x8, x7, x19
eor	x12, x12, x6
eor	x12, x8, x12
bic	x8, x3, x15
eor	x15, x8, x10
bic	x8, x2, x14
eor	x1, x8, x11
bic	x8, x13, x9
eor	x8, x8, x24
bic	x9, x30, x4
eor	x11, x9, x26
str	x11, [sp, #0x40]
bic	x9, x4, x26
eor	x30, x9, x23
bic	x9, x0, x28
eor	x9, x9, x22
eor	x10, x15, x1
eor	x10, x10, x8
eor	x13, x9, x30
eor	x10, x10, x13
eor	x12, x12, x11
lsl	w13, w17, #1
eor	x13, x13, x12
lsl	w12, w12, #1
ldr	x11, [sp, #0x28]
eor	x16, x12, x11
ror	x12, x11, #0x3f
mov	w12, w12
eor	x14, x12, x5
ror	x11, x5, #0x3f
mov	w11, w11
eor	x2, x11, x10
lsl	w10, w10, #1
eor	x0, x10, x17
eor	x10, x14, x20
ror	x10, x10, #0x2c
mov	w11, w10
str	x11, [sp, #0x48]
ldur	x10, [x29, #-0x18]
eor	x10, x13, x10
ror	x10, x10, #0x24
mov	w12, w10
str	x12, [sp, #0x28]
eor	x10, x2, x6
lsr	x4, x10, #3
bic	x10, x11, x12
eor	x11, x10, x4
stur	x11, [x29, #-0x38]
eor	x9, x16, x9
ror	x9, x9, #0x3e
mov	w28, w9
ldr	x9, [sp, #0x18]
eor	x9, x13, x9
lsr	x24, x9, #9
eor	x9, x2, x7
lsr	x23, x9, #2
bic	x9, x24, x23
eor	x10, x9, x28
eor	x9, x16, x1
ubfx	x22, x9, #20, #32
ldur	x9, [x29, #-0x58]
eor	x20, x0, x9
eor	x9, x14, x25
ror	x9, x9, #0x32
mov	w3, w9
bic	x9, x22, x20
eor	x9, x9, x3
stp	x10, x9, [x29, #-0x18]
eor	x9, x10, x9
eor	x10, x11, x9
eor	w9, w2, w19
lsl	w25, w9, #6
eor	x9, x16, x15
ror	x9, x9, #0x3f
mov	w26, w9
ldur	x9, [x29, #-0x48]
eor	w9, w0, w9
lsl	w1, w9, #18
bic	x9, x25, x26
eor	x12, x9, x1
stur	x12, [x29, #-0x20]
ldur	x9, [x29, #-0x40]
eor	x9, x0, x9
lsr	x6, x9, #28
eor	x9, x14, x27
ror	x9, x9, #0x25
mov	w27, w9
ldr	x9, [sp, #0x38]
eor	x9, x13, x9
lsr	x17, x9, #8
bic	x11, x6, x27
eor	x9, x11, x17
stur	x9, [x29, #-0x58]
eor	x11, x9, x12
eor	x9, x10, x11
str	x9, [sp, #0x38]
ldur	x9, [x29, #-0x50]
eor	w10, w13, w9
ldr	x9, [sp, #0x58]
eor	w5, w13, w9
ldr	x9, [sp, #0x30]
eor	x11, x2, x9
ldr	x9, [sp, #0x40]
eor	w2, w2, w9
eor	x15, x16, x30
eor	x16, x16, x8
ldur	x8, [x29, #-0x30]
eor	w9, w0, w8
ldur	x8, [x29, #-0x28]
eor	x0, x0, x8
ldr	x8, [sp, #0x50]
eor	x30, x14, x8
ldr	x8, [sp, #0x60]
eor	x14, x14, x8
lsl	w12, w10, #21
lsr	x13, x11, #21
bic	x11, x3, x12
eor	x7, x11, x13
str	x7, [sp, #0x60]
ubfx	x10, x15, #19, #32
lsl	w15, w9, #3
bic	x9, x4, x10
eor	x19, x9, x15
stur	x19, [x29, #-0x28]
ror	x9, x30, #0x38
mov	w8, w9
lsl	w11, w5, #25
bic	x5, x1, x8
eor	x5, x5, x11
lsr	x9, x0, #23
ubfx	x30, x14, #25, #32
bic	x14, x28, x9
eor	x14, x14, x30
str	x14, [sp, #0x58]
eor	x7, x7, x19
eor	x0, x5, x14
eor	x7, x7, x0
lsl	w2, w2, #15
ldr	x19, [sp, #0x28]
bic	x14, x19, x4
eor	x4, x14, x10
str	x4, [sp, #0x30]
bic	x0, x20, x3
stur	x0, [x29, #-0x40]
eor	x14, x12, x2
eor	x0, x0, x14
bic	x14, x27, x17
eor	x3, x14, x4
eor	x0, x0, x3
bic	x1, x26, x1
eor	x4, x1, x8
bic	x1, x23, x28
eor	x1, x1, x9
stur	x1, [x29, #-0x48]
eor	x1, x4, x1
eor	x0, x0, x1
bic	x1, x17, x2
ror	x16, x16, #0x36
mov	w16, w16
bic	x12, x12, x13
eor	x12, x12, x22
str	x12, [sp, #0x40]
bic	x10, x10, x15
ldr	x3, [sp, #0x48]
eor	x17, x10, x3
bic	x8, x8, x11
eor	x28, x8, x25
eor	x8, x12, x17
eor	x8, x8, x28
bic	x10, x2, x16
eor	x10, x10, x6
bic	x9, x9, x30
eor	x2, x9, x24
eor	x9, x2, x10
eor	x8, x8, x9
bic	x9, x13, x22
mov	w12, #0x8009
movk	w12, #0x8000, lsl #16
eor	x12, x20, x12
eor	x20, x12, x9
str	x20, [sp, #0x20]
bic	x9, x15, x3
eor	x13, x9, x19
bic	x9, x11, x25
eor	x12, x9, x26
eor	x11, x1, x16
bic	x9, x16, x6
eor	x1, x9, x27
bic	x9, x30, x24
eor	x6, x9, x23
eor	x9, x20, x1
eor	x9, x9, x13
eor	x15, x6, x12
eor	x15, x9, x15
eor	x9, x7, x11
ldr	x3, [sp, #0x38]
lsl	w16, w3, #1
eor	x25, x16, x9
ror	x16, x0, #0x3f
mov	w16, w16
eor	x22, x16, x8
lsl	w9, w9, #1
eor	x9, x9, x15
lsl	w8, w8, #1
ror	x15, x15, #0x3f
eor	x8, x8, x3
mov	w15, w15
eor	x0, x15, x0
eor	w14, w25, w14
lsl	w15, w14, #21
str	x15, [sp, #0x48]
eor	x14, x22, x5
lsr	x7, x14, #21
eor	x14, x9, x17
ubfx	x26, x14, #20, #32
bic	x14, x15, x7
eor	x14, x14, x26
stur	x14, [x29, #-0x30]
eor	x10, x9, x10
ubfx	x20, x10, #19, #32
eor	w10, w8, w12
lsl	w12, w10, #3
str	x12, [sp, #0x50]
ldur	x10, [x29, #-0x38]
eor	x10, x0, x10
ror	x10, x10, #0x2c
mov	w16, w10
bic	x10, x20, x12
eor	x15, x10, x16
stur	x15, [x29, #-0x50]
ldur	x10, [x29, #-0x58]
eor	x10, x0, x10
ror	x10, x10, #0x38
mov	w30, w10
eor	w10, w25, w4
lsl	w12, w10, #25
str	x12, [sp, #0x28]
ldur	x10, [x29, #-0x28]
eor	w10, w22, w10
lsl	w24, w10, #6
bic	x10, x30, x12
eor	x12, x10, x24
stur	x12, [x29, #-0x28]
eor	x10, x14, x15
eor	x10, x10, x12
eor	w11, w22, w11
lsl	w27, w11, #15
eor	x11, x9, x28
ror	x11, x11, #0x36
mov	w28, w11
eor	x11, x8, x13
lsr	x23, x11, #28
bic	x11, x27, x28
eor	x17, x11, x23
stur	x17, [x29, #-0x38]
eor	x11, x8, x1
lsr	x13, x11, #23
ldur	x11, [x29, #-0x20]
eor	x12, x0, x11
ubfx	x19, x12, #25, #32
ldr	x11, [sp, #0x30]
eor	x12, x25, x11
lsr	x3, x12, #9
bic	x14, x13, x19
eor	x11, x14, x3
stur	x11, [x29, #-0x20]
eor	x14, x11, x17
eor	x10, x10, x14
stur	x10, [x29, #-0x58]
ldp	x11, x10, [sp, #0x58]
eor	x4, x22, x11
eor	x17, x22, x10
eor	x1, x9, x2
ldr	x10, [sp, #0x40]
eor	x2, x9, x10
ldr	x9, [sp, #0x20]
eor	x10, x8, x9
eor	w6, w8, w6
ldp	x9, x8, [x29, #-0x18]
eor	x22, x0, x9
eor	x0, x0, x8
ldp	x9, x8, [x29, #-0x48]
eor	x8, x25, x8
eor	x14, x25, x9
ror	x8, x8, #0x24
mov	w12, w8
lsr	x25, x4, #3
bic	x8, x16, x12
eor	x5, x8, x25
ror	x8, x1, #0x3e
mov	w4, w8
lsr	x15, x17, #2
bic	x17, x3, x15
eor	x8, x17, x4
stur	x8, [x29, #-0x18]
ror	x17, x22, #0x32
mov	w9, w17
bic	x17, x26, x10
eor	x11, x17, x9
stp	x11, x5, [x29, #-0x48]
eor	x17, x8, x11
eor	x1, x5, x17
ror	x17, x2, #0x3f
mov	w17, w17
lsl	w6, w6, #18
bic	x2, x24, x17
eor	x8, x2, x6
str	x8, [sp, #0x30]
ror	x0, x0, #0x25
mov	w2, w0
lsr	x11, x14, #8
bic	x14, x23, x2
eor	x14, x14, x11
stur	x14, [x29, #-0x10]
eor	x14, x14, x8
eor	x22, x1, x14
bic	x14, x7, x26
mov	w0, #-0x7fffffff
add	x0, x0, #0x9
eor	x0, x10, x0
eor	x26, x0, x14
bic	x14, x12, x25
eor	x0, x14, x20
str	x0, [sp, #0x20]
bic	x1, x10, x9
ldr	x8, [sp, #0x48]
eor	x10, x8, x27
eor	x10, x1, x10
bic	x14, x2, x11
eor	x14, x14, x0
bic	x0, x2, x11
str	x0, [sp, #0x60]
eor	x10, x10, x14
bic	x14, x17, x6
eor	x5, x14, x30
bic	x0, x15, x4
eor	x14, x0, x13
str	x14, [sp, #0x38]
eor	x0, x5, x14
eor	x10, x10, x0
bic	x6, x6, x30
bic	x9, x9, x8
eor	x0, x9, x7
bic	x9, x25, x20
bic	x8, x11, x27
bic	x13, x4, x13
ldr	x11, [sp, #0x28]
eor	x20, x6, x11
ldr	x14, [sp, #0x50]
eor	x7, x9, x14
eor	x4, x13, x19
eor	x9, x0, x7
eor	x13, x20, x4
eor	x9, x9, x13
bic	x13, x14, x16
eor	x16, x13, x12
bic	x11, x11, x24
eor	x13, x11, x17
eor	x17, x8, x28
bic	x8, x28, x23
eor	x11, x8, x2
bic	x8, x19, x3
eor	x12, x8, x15
stp	x12, x11, [sp, #0x50]
eor	x8, x26, x11
eor	x8, x8, x16
eor	x11, x12, x13
eor	x12, x8, x11
mov	w8, #0x82
mov	w11, #0x8009
movk	w11, #0x8000, lsl #16
orr	x15, x11, x8
ror	x8, x10, #0x3f
mov	w8, w8
ldur	x11, [x29, #-0x58]
eor	x8, x8, x11
lsl	w11, w11, #1
eor	x28, x11, x22
eor	x19, x28, x26
eor	x11, x8, x20
lsr	x14, x11, #21
str	x14, [sp, #0x48]
eor	x2, x9, x17
lsl	w9, w2, #1
eor	x11, x9, x12
ldur	x9, [x29, #-0x50]
eor	x9, x11, x9
ubfx	x3, x9, #20, #32
str	x3, [sp, #0x40]
eor	x9, x19, x15
bic	x15, x14, x3
eor	x14, x9, x15
stur	x14, [x29, #-0x58]
ror	x9, x12, #0x3f
mov	w9, w9
eor	x9, x9, x10
lsl	w10, w22, #1
eor	x15, x10, x2
eor	w10, w28, w13
ldur	x12, [x29, #-0x40]
eor	x12, x9, x12
ror	x12, x12, #0x2c
lsl	w25, w10, #3
mov	w26, w12
eor	x10, x15, x1
ror	x10, x10, #0x24
mov	w23, w10
bic	x10, x25, x26
eor	x20, x10, x23
stur	x20, [x29, #-0x40]
eor	w10, w15, w5
lsl	w6, w10, #25
eor	w10, w8, w7
lsl	w22, w10, #6
ldur	x10, [x29, #-0x30]
eor	x10, x11, x10
ror	x10, x10, #0x3f
mov	w27, w10
bic	x10, x6, x22
eor	x13, x10, x27
ldur	x10, [x29, #-0x28]
eor	x10, x11, x10
ror	x10, x10, #0x36
mov	w5, w10
eor	x10, x28, x16
lsr	x24, x10, #28
ldur	x10, [x29, #-0x48]
eor	x10, x9, x10
ror	x10, x10, #0x25
mov	w1, w10
bic	x12, x5, x24
eor	x10, x12, x1
stp	x13, x10, [x29, #-0x30]
ldr	x12, [sp, #0x30]
eor	x12, x9, x12
ubfx	x3, x12, #25, #32
ldr	x12, [sp, #0x20]
eor	x12, x15, x12
lsr	x30, x12, #9
eor	x12, x8, x0
lsr	x0, x12, #2
bic	x12, x3, x30
eor	x16, x12, x0
stur	x16, [x29, #-0x48]
eor	x12, x14, x10
eor	x12, x12, x20
eor	x13, x16, x13
eor	x10, x12, x13
str	x10, [sp, #0x30]
eor	w12, w8, w17
eor	x8, x8, x4
ldr	x10, [sp, #0x38]
eor	x13, x15, x10
ldr	x10, [sp, #0x60]
eor	w15, w15, w10
lsr	x16, x13, #8
lsl	w2, w12, #15
lsr	x14, x8, #3
ldur	x8, [x29, #-0x38]
eor	x8, x11, x8
ubfx	x17, x8, #19, #32
bic	x8, x23, x14
eor	x12, x8, x17
str	x12, [sp, #0x20]
ldur	x8, [x29, #-0x18]
eor	x8, x9, x8
ror	x8, x8, #0x32
mov	w13, w8
lsl	w7, w15, #21
bic	x20, x19, x13
eor	x8, x7, x2
eor	x8, x20, x8
bic	x10, x1, x16
eor	x4, x10, x12
bic	x10, x1, x16
stur	x10, [x29, #-0x50]
eor	x10, x8, x4
ldur	x8, [x29, #-0x10]
eor	x8, x9, x8
ldur	x9, [x29, #-0x20]
eor	x9, x11, x9
ldp	x11, x12, [sp, #0x50]
eor	w11, w28, w11
eor	x4, x28, x12
lsl	w28, w11, #18
ror	x8, x8, #0x38
mov	w12, w8
bic	x11, x27, x28
eor	x8, x11, x12
str	x8, [sp, #0x58]
ror	x9, x9, #0x3e
mov	w11, w9
lsr	x4, x4, #23
bic	x9, x0, x11
eor	x9, x9, x4
str	x9, [sp, #0x38]
eor	x9, x8, x9
eor	x15, x10, x9
bic	x10, x26, x23
eor	x23, x10, x14
bic	x10, x30, x0
eor	x0, x10, x11
ldr	x9, [sp, #0x40]
bic	x10, x9, x19
eor	x19, x10, x13
eor	x10, x0, x19
eor	x10, x23, x10
bic	x27, x22, x27
eor	x8, x27, x28
str	x8, [sp, #0x60]
bic	x1, x24, x1
eor	x1, x1, x16
str	x1, [sp, #0x50]
eor	x1, x1, x8
eor	x1, x10, x1
bic	x10, x13, x7
ldr	x8, [sp, #0x48]
eor	x13, x10, x8
bic	x10, x14, x17
eor	x27, x10, x25
bic	x10, x28, x12
eor	x14, x10, x6
str	x14, [sp, #0x28]
bic	x10, x11, x4
eor	x10, x10, x3
eor	x11, x13, x27
eor	x14, x14, x10
eor	x11, x11, x14
bic	x14, x7, x8
eor	x28, x14, x9
bic	x14, x17, x25
eor	x26, x14, x26
bic	x8, x12, x6
eor	x9, x8, x22
bic	x8, x16, x2
eor	x7, x8, x5
bic	x8, x2, x5
eor	x16, x8, x24
bic	x8, x4, x3
eor	x12, x8, x30
eor	x8, x28, x26
eor	x8, x8, x9
mov	x2, x9
eor	x14, x12, x16
eor	x8, x8, x14
eor	x11, x11, x7
lsl	w14, w1, #1
eor	x17, x14, x11
lsl	w11, w11, #1
ldr	x9, [sp, #0x30]
eor	x30, x11, x9
ror	x11, x9, #0x3f
mov	w11, w11
eor	x14, x11, x15
ror	x9, x15, #0x3f
mov	w9, w9
eor	x9, x9, x8
lsl	w8, w8, #1
eor	x8, x8, x1
eor	x11, x14, x23
ror	x11, x11, #0x2c
eor	x15, x17, x20
ror	x15, x15, #0x24
mov	w11, w11
str	x11, [sp, #0x40]
mov	w15, w15
str	x15, [sp, #0x10]
eor	x10, x9, x10
lsr	x5, x10, #3
bic	x10, x11, x15
eor	x15, x10, x5
stur	x15, [x29, #-0x38]
eor	x10, x30, x12
ror	x10, x10, #0x3e
mov	w20, w10
ldr	x10, [sp, #0x20]
eor	x10, x17, x10
lsr	x11, x10, #9
str	x11, [sp, #0x30]
eor	x10, x9, x13
lsr	x10, x10, #2
str	x10, [sp, #0x18]
bic	x10, x11, x10
eor	x11, x10, x20
stur	x11, [x29, #-0x18]
eor	x10, x30, x26
ubfx	x24, x10, #20, #32
ldur	x10, [x29, #-0x58]
eor	x12, x8, x10
str	x12, [sp, #0x8]
eor	x10, x14, x0
ror	x10, x10, #0x32
mov	w3, w10
bic	x10, x24, x12
eor	x10, x10, x3
stur	x10, [x29, #-0x10]
eor	x10, x11, x10
eor	x12, x15, x10
eor	w10, w9, w27
lsl	w27, w10, #6
eor	x10, x30, x28
ror	x10, x10, #0x3f
mov	w28, w10
ldur	x10, [x29, #-0x48]
eor	w10, w8, w10
lsl	w1, w10, #18
bic	x10, x27, x28
eor	x11, x10, x1
stur	x11, [x29, #-0x20]
ldur	x10, [x29, #-0x40]
eor	x10, x8, x10
lsr	x23, x10, #28
eor	x10, x14, x19
ror	x10, x10, #0x25
mov	w22, w10
ldr	x10, [sp, #0x38]
eor	x10, x17, x10
lsr	x15, x10, #8
bic	x0, x23, x22
eor	x10, x0, x15
stur	x10, [x29, #-0x58]
eor	x0, x10, x11
eor	x10, x12, x0
str	x10, [sp, #0x38]
ldur	x10, [x29, #-0x50]
eor	w12, w17, w10
ldr	x10, [sp, #0x58]
eor	w11, w17, w10
ldr	x10, [sp, #0x28]
eor	x6, x9, x10
eor	w25, w9, w7
eor	x9, x30, x16
eor	x0, x30, x2
ldur	x10, [x29, #-0x30]
eor	w7, w8, w10
ldur	x10, [x29, #-0x28]
eor	x30, x8, x10
ldr	x8, [sp, #0x50]
eor	x19, x14, x8
ldr	x8, [sp, #0x60]
eor	x14, x14, x8
lsl	w16, w12, #21
lsr	x6, x6, #21
bic	x12, x3, x16
eor	x17, x12, x6
stur	x17, [x29, #-0x50]
ubfx	x10, x9, #19, #32
lsl	w2, w7, #3
bic	x9, x5, x10
eor	x4, x9, x2
stur	x4, [x29, #-0x28]
ror	x9, x19, #0x38
mov	w8, w9
lsl	w13, w11, #25
bic	x12, x1, x8
eor	x26, x12, x13
lsr	x9, x30, #23
ubfx	x30, x14, #25, #32
bic	x12, x20, x9
eor	x14, x12, x30
str	x14, [sp, #0x60]
eor	x12, x17, x4
eor	x14, x26, x14
eor	x11, x12, x14
stur	x11, [x29, #-0x30]
lsl	w25, w25, #15
ldp	x11, x4, [sp, #0x8]
bic	x12, x4, x5
eor	x17, x12, x10
str	x17, [sp, #0x20]
bic	x14, x11, x3
stur	x14, [x29, #-0x40]
eor	x12, x16, x25
eor	x14, x14, x12
bic	x7, x22, x15
eor	x17, x7, x17
eor	x14, x14, x17
bic	x17, x28, x1
eor	x19, x17, x8
ldr	x12, [sp, #0x18]
bic	x1, x12, x20
eor	x1, x1, x9
stur	x1, [x29, #-0x48]
eor	x1, x19, x1
eor	x1, x14, x1
bic	x20, x15, x25
ror	x14, x0, #0x36
mov	w0, w14
bic	x14, x16, x6
eor	x15, x14, x24
str	x15, [sp, #0x48]
bic	x10, x10, x2
ldr	x5, [sp, #0x40]
eor	x14, x10, x5
bic	x8, x8, x13
eor	x17, x8, x27
eor	x8, x15, x14
eor	x8, x8, x17
bic	x15, x25, x0
eor	x15, x15, x23
bic	x9, x9, x30
ldr	x10, [sp, #0x30]
eor	x25, x9, x10
eor	x9, x25, x15
eor	x9, x8, x9
bic	x8, x6, x24
mov	w16, #0xb
mov	x3, #0x80
movk	x3, #0x8000, lsl #48
orr	x16, x3, x16
eor	x16, x11, x16
eor	x6, x16, x8
bic	x8, x2, x5
eor	x8, x8, x4
bic	x11, x13, x27
eor	x11, x11, x28
eor	x27, x20, x0
bic	x13, x0, x23
eor	x16, x13, x22
bic	x13, x30, x10
eor	x3, x13, x12
eor	x13, x6, x16
eor	x13, x13, x8
eor	x0, x3, x11
eor	x13, x13, x0
ldur	x10, [x29, #-0x30]
eor	x0, x10, x27
ldr	x10, [sp, #0x38]
lsl	w2, w10, #1
eor	x20, x2, x0
ror	x2, x1, #0x3f
mov	w2, w2
eor	x24, x2, x9
lsl	w0, w0, #1
eor	x30, x0, x13
lsl	w9, w9, #1
ror	x13, x13, #0x3f
eor	x2, x9, x10
mov	w9, w13
eor	x0, x9, x1
eor	w9, w20, w7
lsl	w10, w9, #21
str	x10, [sp, #0x40]
eor	x9, x24, x26
lsr	x12, x9, #21
str	x12, [sp, #0x18]
eor	x9, x30, x14
ubfx	x28, x9, #20, #32
bic	x9, x10, x12
eor	x10, x9, x28
stur	x10, [x29, #-0x30]
eor	x9, x30, x15
ubfx	x22, x9, #19, #32
eor	w9, w2, w11
lsl	w11, w9, #3
str	x11, [sp, #0x50]
ldur	x9, [x29, #-0x38]
eor	x9, x0, x9
ror	x9, x9, #0x2c
mov	w1, w9
bic	x9, x22, x11
eor	x12, x9, x1
str	x12, [sp, #0x58]
ldur	x9, [x29, #-0x58]
eor	x9, x0, x9
ror	x9, x9, #0x38
mov	w13, w9
eor	w9, w20, w19
lsl	w11, w9, #25
stur	x11, [x29, #-0x58]
ldur	x9, [x29, #-0x28]
eor	w9, w24, w9
lsl	w14, w9, #6
str	x14, [sp, #0x8]
bic	x9, x13, x11
eor	x11, x9, x14
stur	x11, [x29, #-0x28]
eor	x9, x10, x12
eor	x9, x9, x11
eor	w10, w24, w27
lsl	w27, w10, #15
eor	x10, x30, x17
ror	x10, x10, #0x36
mov	w10, w10
str	x10, [sp, #0x28]
eor	x8, x2, x8
lsr	x5, x8, #28
bic	x8, x27, x10
eor	x10, x8, x5
stur	x10, [x29, #-0x38]
eor	x8, x2, x16
lsr	x4, x8, #23
ldur	x8, [x29, #-0x20]
eor	x8, x0, x8
ubfx	x23, x8, #25, #32
ldr	x8, [sp, #0x20]
eor	x8, x20, x8
lsr	x19, x8, #9
bic	x8, x4, x23
eor	x8, x8, x19
stur	x8, [x29, #-0x20]
eor	x8, x8, x10
eor	x8, x9, x8
str	x8, [sp, #0x20]
ldr	x8, [sp, #0x60]
eor	x8, x24, x8
ldur	x9, [x29, #-0x50]
eor	x9, x24, x9
eor	x14, x30, x25
ldr	x10, [sp, #0x48]
eor	x7, x30, x10
eor	x10, x2, x6
eor	w26, w2, w3
ldur	x11, [x29, #-0x18]
eor	x6, x0, x11
ldur	x11, [x29, #-0x10]
eor	x0, x0, x11
ldur	x11, [x29, #-0x40]
eor	x3, x20, x11
ldur	x11, [x29, #-0x48]
eor	x20, x20, x11
ror	x3, x3, #0x24
mov	w24, w3
lsr	x15, x8, #3
bic	x3, x1, x24
eor	x30, x3, x15
ror	x14, x14, #0x3e
mov	w25, w14
lsr	x3, x9, #2
bic	x9, x19, x3
eor	x8, x9, x25
stur	x8, [x29, #-0x18]
ror	x9, x6, #0x32
mov	w2, w9
bic	x9, x28, x10
eor	x9, x9, x2
stur	x9, [x29, #-0x48]
eor	x9, x8, x9
eor	x14, x30, x9
ror	x9, x7, #0x3f
mov	w6, w9
lsl	w11, w26, #18
ldr	x17, [sp, #0x8]
bic	x9, x17, x6
eor	x8, x9, x11
str	x8, [sp, #0x30]
ror	x9, x0, #0x25
mov	w16, w9
lsr	x12, x20, #8
bic	x0, x5, x16
eor	x0, x0, x12
stur	x0, [x29, #-0x10]
eor	x0, x0, x8
eor	x20, x14, x0
ldr	x14, [sp, #0x18]
bic	x0, x14, x28
mov	x8, #0x8002
movk	x8, #0x8000, lsl #48
add	x7, x8, #0x87
eor	x7, x10, x7
eor	x7, x7, x0
bic	x0, x24, x15
eor	x8, x0, x22
str	x8, [sp, #0x10]
bic	x26, x10, x2
ldr	x9, [sp, #0x40]
eor	x10, x9, x27
eor	x10, x26, x10
bic	x0, x16, x12
eor	x0, x0, x8
bic	x28, x16, x12
stur	x28, [x29, #-0x50]
eor	x0, x10, x0
bic	x10, x6, x11
eor	x10, x10, x13
bic	x28, x3, x25
eor	x8, x28, x4
str	x8, [sp, #0x38]
eor	x28, x10, x8
eor	x0, x0, x28
bic	x28, x11, x13
bic	x13, x2, x9
eor	x2, x13, x14
bic	x11, x15, x22
bic	x9, x12, x27
bic	x13, x25, x4
ldur	x12, [x29, #-0x58]
eor	x8, x28, x12
ldr	x15, [sp, #0x50]
eor	x22, x11, x15
eor	x27, x13, x23
eor	x11, x2, x22
eor	x13, x8, x27
eor	x11, x11, x13
bic	x13, x15, x1
eor	x13, x13, x24
bic	x15, x12, x17
eor	x15, x15, x6
ldp	x14, x12, [sp, #0x20]
eor	x28, x9, x12
bic	x9, x12, x5
eor	x12, x9, x16
str	x12, [sp, #0x60]
bic	x9, x23, x19
eor	x19, x9, x3
eor	x9, x7, x12
eor	x9, x9, x13
eor	x12, x19, x15
eor	x9, x9, x12
ror	x12, x0, #0x3f
mov	w12, w12
eor	x12, x12, x14
lsl	w16, w14, #1
eor	x25, x16, x20
eor	x24, x25, x7
eor	x8, x12, x8
lsr	x17, x8, #21
eor	x8, x11, x28
lsl	w11, w8, #1
eor	x11, x11, x9
ldr	x16, [sp, #0x58]
eor	x16, x11, x16
ubfx	x1, x16, #20, #32
stp	x1, x17, [sp, #0x40]
mov	x14, #0x8002
movk	x14, #0x8000, lsl #48
orr	x16, x14, #0x1
eor	x16, x24, x16
bic	x17, x17, x1
eor	x16, x16, x17
stur	x16, [x29, #-0x58]
ror	x9, x9, #0x3f
mov	w9, w9
eor	x3, x9, x0
lsl	w9, w20, #1
eor	x8, x9, x8
eor	w9, w25, w15
lsl	w14, w9, #3
str	x14, [sp, #0x28]
eor	x9, x3, x30
ror	x9, x9, #0x2c
mov	w30, w9
eor	x9, x8, x26
ror	x9, x9, #0x24
mov	w17, w9
bic	x9, x14, x30
eor	x15, x9, x17
stur	x15, [x29, #-0x40]
eor	w9, w8, w10
lsl	w20, w9, #25
eor	w9, w12, w22
lsl	w22, w9, #6
ldur	x9, [x29, #-0x30]
eor	x9, x11, x9
ror	x9, x9, #0x3f
mov	w6, w9
bic	x9, x20, x22
eor	x14, x9, x6
ldur	x9, [x29, #-0x28]
eor	x9, x11, x9
ror	x9, x9, #0x36
mov	w23, w9
eor	x9, x25, x13
lsr	x26, x9, #28
ldur	x9, [x29, #-0x48]
eor	x9, x3, x9
ror	x9, x9, #0x25
mov	w0, w9
bic	x9, x23, x26
eor	x10, x9, x0
stp	x14, x10, [x29, #-0x30]
ldr	x9, [sp, #0x30]
eor	x9, x3, x9
ubfx	x7, x9, #25, #32
ldr	x9, [sp, #0x10]
eor	x9, x8, x9
lsr	x5, x9, #9
eor	x9, x12, x2
lsr	x4, x9, #2
bic	x9, x7, x5
eor	x13, x9, x4
stur	x13, [x29, #-0x48]
eor	x9, x16, x10
eor	x9, x9, x15
eor	x10, x13, x14
eor	x9, x9, x10
str	x9, [sp, #0x20]
eor	w9, w12, w28
eor	x10, x12, x27
ldr	x12, [sp, #0x38]
eor	x12, x8, x12
ldur	x13, [x29, #-0x50]
eor	w14, w8, w13
lsr	x16, x12, #8
lsl	w1, w9, #15
lsr	x13, x10, #3
ldur	x8, [x29, #-0x38]
eor	x8, x11, x8
ubfx	x28, x8, #19, #32
ldur	x8, [x29, #-0x18]
eor	x8, x3, x8
ror	x8, x8, #0x32
bic	x9, x17, x13
eor	x9, x9, x28
stur	x9, [x29, #-0x18]
mov	w12, w8
lsl	w15, w14, #21
bic	x27, x24, x12
eor	x10, x15, x1
eor	x10, x27, x10
bic	x8, x0, x16
eor	x14, x8, x9
bic	x8, x0, x16
stur	x8, [x29, #-0x50]
eor	x2, x10, x14
ldur	x8, [x29, #-0x10]
eor	x10, x3, x8
ldur	x8, [x29, #-0x20]
eor	x11, x11, x8
eor	w14, w25, w19
ldr	x8, [sp, #0x60]
eor	x3, x25, x8
lsl	w9, w14, #18
ror	x10, x10, #0x38
mov	w10, w10
bic	x14, x6, x9
eor	x19, x14, x10
str	x19, [sp, #0x58]
ror	x11, x11, #0x3e
mov	w8, w11
lsr	x14, x3, #23
bic	x11, x4, x8
eor	x11, x11, x14
str	x11, [sp, #0x38]
eor	x11, x19, x11
eor	x11, x2, x11
bic	x17, x30, x17
eor	x2, x17, x13
bic	x17, x5, x4
eor	x19, x17, x8
ldr	x4, [sp, #0x40]
bic	x17, x4, x24
eor	x17, x17, x12
str	x17, [sp, #0x18]
eor	x17, x19, x17
eor	x17, x2, x17
bic	x3, x22, x6
eor	x3, x3, x9
str	x3, [sp, #0x60]
bic	x0, x26, x0
eor	x0, x0, x16
str	x0, [sp, #0x50]
eor	x0, x0, x3
eor	x6, x17, x0
bic	x12, x12, x15
ldr	x17, [sp, #0x48]
eor	x0, x12, x17
bic	x12, x13, x28
ldr	x24, [sp, #0x28]
eor	x3, x12, x24
bic	x9, x9, x10
eor	x9, x9, x20
str	x9, [sp, #0x30]
bic	x8, x8, x14
eor	x13, x8, x7
eor	x8, x0, x3
eor	x9, x9, x13
eor	x8, x8, x9
bic	x9, x15, x17
eor	x15, x9, x4
bic	x9, x28, x24
eor	x9, x9, x30
bic	x10, x10, x20
eor	x24, x10, x22
bic	x10, x16, x1
eor	x28, x10, x23
bic	x10, x1, x23
eor	x16, x10, x26
bic	x10, x14, x7
eor	x12, x10, x5
eor	x10, x15, x9
eor	x10, x10, x24
eor	x14, x12, x16
eor	x1, x10, x14
ldr	x4, [sp, #0x20]
ror	x10, x4, #0x3f
mov	w10, w10
eor	x10, x10, x11
eor	x8, x8, x28
lsl	w14, w6, #1
eor	x17, x14, x8
ror	x11, x11, #0x3f
lsl	w8, w8, #1
eor	x14, x8, x4
mov	w8, w11
eor	x8, x8, x1
lsl	w11, w1, #1
eor	x1, x11, x6
eor	x11, x10, x2
ror	x11, x11, #0x2c
mov	w2, w11
str	x2, [sp, #0x48]
eor	x11, x17, x27
ror	x11, x11, #0x24
mov	w5, w11
str	x5, [sp, #0x20]
eor	x11, x8, x13
lsr	x4, x11, #3
bic	x11, x2, x5
eor	x13, x11, x4
stur	x13, [x29, #-0x38]
eor	x11, x14, x12
ror	x11, x11, #0x3e
mov	w30, w11
ldur	x11, [x29, #-0x18]
eor	x11, x17, x11
lsr	x12, x11, #9
str	x12, [sp, #0x40]
eor	x11, x8, x0
lsr	x25, x11, #2
bic	x11, x12, x25
eor	x11, x11, x30
eor	x9, x14, x9
ubfx	x22, x9, #20, #32
ldur	x9, [x29, #-0x58]
eor	x23, x1, x9
eor	x9, x10, x19
ror	x9, x9, #0x32
mov	w2, w9
bic	x9, x22, x23
eor	x9, x9, x2
stp	x11, x9, [x29, #-0x18]
eor	x9, x11, x9
eor	x9, x13, x9
eor	w11, w8, w3
eor	x15, x14, x15
ror	x15, x15, #0x3f
lsl	w26, w11, #6
mov	w27, w15
ldp	x11, x12, [x29, #-0x48]
eor	w11, w1, w11
lsl	w0, w11, #18
bic	x15, x26, x27
eor	x11, x15, x0
stur	x11, [x29, #-0x20]
eor	x15, x1, x12
lsr	x19, x15, #28
ldr	x12, [sp, #0x18]
eor	x15, x10, x12
ror	x15, x15, #0x25
mov	w5, w15
ldr	x12, [sp, #0x38]
eor	x15, x17, x12
lsr	x3, x15, #8
bic	x15, x19, x5
eor	x12, x15, x3
stur	x12, [x29, #-0x58]
eor	x15, x12, x11
eor	x9, x9, x15
str	x9, [sp, #0x28]
ldur	x9, [x29, #-0x50]
eor	w9, w17, w9
ldr	x11, [sp, #0x58]
eor	w15, w17, w11
ldr	x11, [sp, #0x30]
eor	x17, x8, x11
eor	w6, w8, w28
eor	x8, x14, x16
eor	x24, x14, x24
ldur	x11, [x29, #-0x30]
eor	w12, w1, w11
ldur	x11, [x29, #-0x28]
eor	x16, x1, x11
ldr	x11, [sp, #0x50]
eor	x7, x10, x11
ldr	x11, [sp, #0x60]
eor	x11, x10, x11
lsl	w10, w9, #21
lsr	x17, x17, #21
bic	x9, x2, x10
eor	x14, x9, x17
stur	x14, [x29, #-0x50]
ubfx	x28, x8, #19, #32
lsl	w13, w12, #3
bic	x9, x4, x28
eor	x1, x9, x13
stur	x1, [x29, #-0x28]
ror	x9, x7, #0x38
mov	w8, w9
lsl	w12, w15, #25
bic	x15, x0, x8
eor	x20, x15, x12
lsr	x9, x16, #23
ubfx	x11, x11, #25, #32
bic	x15, x30, x9
eor	x16, x15, x11
str	x16, [sp, #0x58]
eor	x15, x14, x1
eor	x16, x20, x16
eor	x1, x15, x16
lsl	w6, w6, #15
ldr	x14, [sp, #0x20]
bic	x15, x14, x4
eor	x4, x15, x28
str	x4, [sp, #0x30]
bic	x16, x23, x2
stur	x16, [x29, #-0x40]
eor	x15, x10, x6
eor	x15, x16, x15
bic	x16, x5, x3
eor	x2, x16, x4
eor	x15, x15, x2
bic	x0, x27, x0
eor	x7, x0, x8
bic	x0, x25, x30
eor	x0, x0, x9
stur	x0, [x29, #-0x48]
eor	x0, x7, x0
eor	x15, x15, x0
ror	x0, x24, #0x36
bic	x3, x3, x6
mov	w4, w0
bic	x10, x10, x17
eor	x2, x10, x22
str	x2, [sp, #0x38]
bic	x10, x28, x13
ldp	x28, x24, [sp, #0x40]
eor	x0, x10, x24
bic	x8, x8, x12
eor	x30, x8, x26
eor	x8, x2, x0
eor	x8, x8, x30
bic	x10, x6, x4
eor	x2, x10, x19
bic	x9, x9, x11
eor	x6, x9, x28
eor	x9, x6, x2
eor	x9, x8, x9
bic	x8, x17, x22
mov	x10, #0x8002
movk	x10, #0x8000, lsl #48
eor	x10, x23, x10
eor	x10, x10, x8
str	x10, [sp, #0x18]
bic	x8, x13, x24
eor	x14, x8, x14
bic	x8, x12, x26
eor	x12, x8, x27
eor	x13, x3, x4
bic	x8, x4, x19
eor	x4, x8, x5
bic	x8, x11, x28
eor	x28, x8, x25
eor	x8, x10, x4
eor	x8, x8, x14
eor	x10, x28, x12
eor	x11, x8, x10
ror	x8, x15, #0x3f
mov	w8, w8
eor	x8, x8, x9
lsl	w9, w9, #1
ldr	x17, [sp, #0x28]
eor	x10, x9, x17
lsl	w9, w17, #1
eor	x1, x1, x13
eor	x27, x9, x1
lsl	w9, w1, #1
eor	x9, x9, x11
ror	x11, x11, #0x3f
mov	w11, w11
eor	x1, x11, x15
eor	w11, w27, w16
lsl	w15, w11, #21
str	x15, [sp, #0x48]
eor	x11, x8, x20
lsr	x26, x11, #21
eor	x11, x9, x0
ubfx	x3, x11, #20, #32
bic	x11, x15, x26
eor	x15, x11, x3
stur	x15, [x29, #-0x30]
eor	x11, x9, x2
ubfx	x24, x11, #19, #32
eor	w11, w10, w12
lsl	w12, w11, #3
str	x12, [sp, #0x50]
ldur	x11, [x29, #-0x38]
eor	x11, x1, x11
ror	x11, x11, #0x2c
mov	w2, w11
bic	x11, x24, x12
eor	x16, x11, x2
str	x16, [sp, #0x60]
ldur	x11, [x29, #-0x58]
eor	x11, x1, x11
ror	x11, x11, #0x38
mov	w22, w11
eor	w11, w27, w7
lsl	w12, w11, #25
stur	x12, [x29, #-0x58]
ldur	x11, [x29, #-0x28]
eor	w11, w8, w11
lsl	w23, w11, #6
bic	x11, x22, x12
eor	x12, x11, x23
stur	x12, [x29, #-0x28]
eor	x11, x15, x16
eor	x11, x11, x12
eor	w12, w8, w13
lsl	w5, w12, #15
eor	x12, x9, x30
ror	x12, x12, #0x36
mov	w25, w12
eor	x12, x10, x14
lsr	x30, x12, #28
bic	x12, x5, x25
eor	x13, x12, x30
stur	x13, [x29, #-0x38]
eor	x12, x10, x4
lsr	x0, x12, #23
ldur	x12, [x29, #-0x20]
eor	x12, x1, x12
ubfx	x20, x12, #25, #32
ldr	x12, [sp, #0x30]
eor	x12, x27, x12
lsr	x19, x12, #9
bic	x12, x0, x20
eor	x12, x12, x19
stur	x12, [x29, #-0x20]
eor	x12, x12, x13
eor	x11, x11, x12
str	x11, [sp, #0x30]
ldr	x11, [sp, #0x58]
eor	x14, x8, x11
ldur	x11, [x29, #-0x50]
eor	x11, x8, x11
eor	x13, x9, x6
ldr	x8, [sp, #0x38]
eor	x9, x9, x8
ldr	x8, [sp, #0x18]
eor	x4, x10, x8
eor	w6, w10, w28
ldur	x8, [x29, #-0x18]
eor	x7, x1, x8
ldur	x8, [x29, #-0x10]
eor	x12, x1, x8
ldp	x10, x8, [x29, #-0x48]
eor	x8, x27, x8
ror	x8, x8, #0x24
eor	x27, x27, x10
mov	w16, w8
lsr	x10, x14, #3
ror	x13, x13, #0x3e
bic	x14, x2, x16
eor	x15, x14, x10
mov	w28, w13
lsr	x17, x11, #2
ror	x13, x7, #0x32
bic	x14, x19, x17
eor	x8, x14, x28
stur	x8, [x29, #-0x18]
mov	w14, w13
bic	x13, x3, x4
eor	x11, x13, x14
stp	x11, x15, [x29, #-0x48]
eor	x13, x8, x11
eor	x13, x15, x13
ror	x9, x9, #0x3f
mov	w15, w9
lsl	w9, w6, #18
bic	x6, x23, x15
eor	x8, x6, x9
str	x8, [sp, #0x38]
ror	x12, x12, #0x25
mov	w12, w12
lsr	x11, x27, #8
bic	x1, x30, x12
eor	x1, x1, x11
stur	x1, [x29, #-0x10]
eor	x1, x1, x8
eor	x7, x13, x1
bic	x13, x26, x3
mov	x1, #0x80
movk	x1, #0x8000, lsl #48
eor	x1, x4, x1
eor	x6, x1, x13
bic	x13, x16, x10
eor	x8, x13, x24
str	x8, [sp, #0x28]
bic	x13, x4, x14
ldr	x27, [sp, #0x48]
eor	x1, x27, x5
eor	x1, x13, x1
bic	x3, x12, x11
eor	x3, x3, x8
bic	x4, x12, x11
stur	x4, [x29, #-0x50]
eor	x1, x1, x3
bic	x3, x15, x9
eor	x3, x3, x22
bic	x4, x17, x28
eor	x8, x4, x0
str	x8, [sp, #0x40]
eor	x4, x3, x8
eor	x4, x1, x4
bic	x8, x9, x22
bic	x14, x14, x27
eor	x1, x14, x26
bic	x10, x10, x24
bic	x9, x11, x5
bic	x14, x28, x0
ldur	x11, [x29, #-0x58]
eor	x8, x8, x11
ldr	x0, [sp, #0x50]
eor	x22, x10, x0
eor	x28, x14, x20
eor	x10, x1, x22
eor	x14, x8, x28
eor	x14, x10, x14
bic	x10, x0, x2
eor	x26, x10, x16
bic	x10, x11, x23
eor	x15, x10, x15
eor	x10, x9, x25
bic	x9, x25, x30
eor	x11, x9, x12
bic	x9, x20, x19
eor	x12, x9, x17
stp	x12, x11, [sp, #0x50]
eor	x9, x6, x11
eor	x9, x9, x26
eor	x11, x12, x15
eor	x9, x9, x11
ror	x11, x4, #0x3f
mov	w11, w11
ldr	x16, [sp, #0x30]
eor	x12, x11, x16
lsl	w11, w16, #1
eor	x24, x11, x7
eor	x5, x24, x6
eor	x8, x12, x8
lsr	x16, x8, #21
str	x16, [sp, #0x48]
eor	x8, x14, x10
lsl	w11, w8, #1
eor	x11, x11, x9
ldr	x14, [sp, #0x60]
eor	x14, x11, x14
ubfx	x6, x14, #20, #32
mov	w14, #0x800a
eor	x14, x5, x14
bic	x16, x16, x6
eor	x23, x14, x16
stur	x23, [x29, #-0x58]
ror	x9, x9, #0x3f
mov	w9, w9
eor	x9, x9, x4
lsl	w14, w7, #1
eor	x8, x14, x8
eor	w14, w24, w15
ldur	x15, [x29, #-0x40]
eor	x15, x9, x15
ror	x15, x15, #0x2c
lsl	w4, w14, #3
mov	w27, w15
eor	x13, x8, x13
ror	x13, x13, #0x24
mov	w0, w13
bic	x13, x4, x27
eor	x20, x13, x0
stur	x20, [x29, #-0x40]
eor	w13, w8, w3
lsl	w7, w13, #25
eor	w13, w12, w22
lsl	w19, w13, #6
ldur	x13, [x29, #-0x30]
eor	x13, x11, x13
ror	x13, x13, #0x3f
mov	w17, w13
bic	x13, x7, x19
eor	x14, x13, x17
ldur	x13, [x29, #-0x28]
eor	x13, x11, x13
ror	x13, x13, #0x36
mov	w22, w13
eor	x13, x24, x26
lsr	x25, x13, #28
ldur	x13, [x29, #-0x48]
eor	x13, x9, x13
ror	x13, x13, #0x25
mov	w26, w13
bic	x13, x22, x25
eor	x16, x13, x26
stp	x14, x16, [x29, #-0x30]
ldr	x13, [sp, #0x38]
eor	x13, x9, x13
ubfx	x2, x13, #25, #32
ldr	x13, [sp, #0x28]
eor	x15, x8, x13
lsr	x30, x15, #9
eor	x15, x12, x1
lsr	x3, x15, #2
bic	x15, x2, x30
eor	x13, x15, x3
stur	x13, [x29, #-0x48]
eor	x15, x23, x16
eor	x15, x15, x20
eor	x16, x13, x14
eor	x13, x15, x16
str	x13, [sp, #0x38]
eor	w10, w12, w10
eor	x15, x12, x28
ldr	x12, [sp, #0x40]
eor	x12, x8, x12
ldur	x13, [x29, #-0x50]
eor	w1, w8, w13
lsr	x28, x12, #8
lsl	w14, w10, #15
lsr	x13, x15, #3
ldur	x8, [x29, #-0x38]
eor	x8, x11, x8
ubfx	x16, x8, #19, #32
bic	x8, x0, x13
eor	x10, x8, x16
str	x10, [sp, #0x28]
ldur	x8, [x29, #-0x18]
eor	x8, x9, x8
ror	x8, x8, #0x32
mov	w12, w8
lsl	w20, w1, #21
bic	x8, x5, x12
eor	x15, x20, x14
eor	x15, x8, x15
bic	x8, x5, x12
stur	x8, [x29, #-0x18]
bic	x8, x26, x28
eor	x1, x8, x10
bic	x8, x26, x28
stur	x8, [x29, #-0x50]
eor	x1, x15, x1
ldur	x8, [x29, #-0x10]
eor	x9, x9, x8
ldur	x8, [x29, #-0x20]
eor	x11, x11, x8
ldp	x10, x8, [sp, #0x50]
eor	w15, w24, w10
eor	x23, x24, x8
lsl	w10, w15, #18
ror	x9, x9, #0x38
mov	w15, w9
bic	x9, x17, x10
eor	x24, x9, x15
str	x24, [sp, #0x58]
ror	x9, x11, #0x3e
mov	w8, w9
lsr	x9, x23, #23
bic	x11, x3, x8
eor	x11, x11, x9
str	x11, [sp, #0x40]
eor	x11, x24, x11
eor	x24, x1, x11
bic	x11, x27, x0
eor	x0, x11, x13
bic	x11, x30, x3
eor	x11, x11, x8
bic	x1, x6, x5
eor	x23, x1, x12
eor	x1, x11, x23
eor	x1, x0, x1
bic	x17, x19, x17
eor	x3, x17, x10
str	x3, [sp, #0x60]
bic	x17, x25, x26
eor	x17, x17, x28
str	x17, [sp, #0x50]
eor	x17, x17, x3
eor	x17, x1, x17
bic	x12, x12, x20
ldr	x1, [sp, #0x48]
eor	x3, x12, x1
bic	x12, x13, x16
eor	x26, x12, x4
bic	x10, x10, x15
eor	x12, x10, x7
str	x12, [sp, #0x30]
bic	x8, x8, x9
eor	x10, x8, x2
eor	x8, x3, x26
eor	x12, x12, x10
eor	x8, x8, x12
bic	x12, x20, x1
eor	x6, x12, x6
bic	x12, x16, x4
eor	x16, x12, x27
bic	x12, x15, x7
eor	x5, x12, x19
bic	x12, x28, x14
eor	x28, x12, x22
bic	x12, x14, x22
eor	x1, x12, x25
bic	x9, x9, x2
eor	x12, x9, x30
eor	x9, x6, x16
eor	x9, x9, x5
eor	x13, x12, x1
eor	x13, x9, x13
eor	x8, x8, x28
lsl	w9, w17, #1
eor	x20, x9, x8
lsl	w8, w8, #1
ldr	x9, [sp, #0x38]
eor	x15, x8, x9
ror	x8, x9, #0x3f
mov	w8, w8
eor	x9, x8, x24
ror	x8, x24, #0x3f
mov	w8, w8
eor	x8, x8, x13
lsl	w13, w13, #1
eor	x24, x13, x17
eor	x13, x9, x0
ror	x13, x13, #0x2c
ldur	x14, [x29, #-0x18]
eor	x14, x20, x14
ror	x14, x14, #0x24
mov	w13, w13
str	x13, [sp, #0x48]
mov	w14, w14
str	x14, [sp, #0x20]
eor	x10, x8, x10
lsr	x2, x10, #3
bic	x10, x13, x14
eor	x14, x10, x2
stur	x14, [x29, #-0x38]
eor	x10, x15, x12
ror	x10, x10, #0x3e
mov	w27, w10
ldr	x10, [sp, #0x28]
eor	x10, x20, x10
lsr	x12, x10, #9
str	x12, [sp, #0x38]
eor	x10, x8, x3
lsr	x19, x10, #2
bic	x10, x12, x19
eor	x12, x10, x27
eor	x10, x15, x16
ubfx	x22, x10, #20, #32
ldur	x10, [x29, #-0x58]
eor	x4, x24, x10
eor	x10, x9, x11
ror	x10, x10, #0x32
mov	w13, w10
bic	x10, x22, x4
eor	x10, x10, x13
stp	x12, x10, [x29, #-0x18]
eor	x10, x12, x10
eor	x16, x14, x10
eor	w10, w8, w26
lsl	w25, w10, #6
eor	x10, x15, x6
ror	x10, x10, #0x3f
mov	w26, w10
ldur	x10, [x29, #-0x48]
eor	w10, w24, w10
lsl	w0, w10, #18
bic	x10, x25, x26
eor	x14, x10, x0
stur	x14, [x29, #-0x20]
ldur	x10, [x29, #-0x40]
eor	x10, x24, x10
lsr	x7, x10, #28
eor	x10, x9, x23
ror	x10, x10, #0x25
mov	w30, w10
ldr	x10, [sp, #0x40]
eor	x10, x20, x10
lsr	x11, x10, #8
bic	x3, x7, x30
eor	x10, x3, x11
stur	x10, [x29, #-0x40]
eor	x3, x10, x14
eor	x10, x16, x3
stur	x10, [x29, #-0x48]
ldur	x10, [x29, #-0x50]
eor	w16, w20, w10
ldr	x10, [sp, #0x58]
eor	w23, w20, w10
ldr	x10, [sp, #0x30]
eor	x6, x8, x10
eor	w12, w8, w28
eor	x1, x15, x1
eor	x14, x15, x5
ldur	x10, [x29, #-0x30]
eor	w15, w24, w10
ldur	x10, [x29, #-0x28]
eor	x17, x24, x10
ldr	x8, [sp, #0x50]
eor	x20, x9, x8
ldr	x10, [sp, #0x60]
eor	x24, x9, x10
lsl	w3, w16, #21
lsr	x10, x6, #21
bic	x16, x13, x3
eor	x8, x16, x10
stur	x8, [x29, #-0x58]
ubfx	x28, x1, #19, #32
lsl	w6, w15, #3
bic	x15, x2, x28
eor	x5, x15, x6
stur	x5, [x29, #-0x30]
ror	x15, x20, #0x38
mov	w15, w15
lsl	w23, w23, #25
bic	x16, x0, x15
eor	x1, x16, x23
lsr	x9, x17, #23
ubfx	x20, x24, #25, #32
bic	x16, x27, x9
eor	x17, x16, x20
str	x17, [sp, #0x60]
eor	x16, x8, x5
eor	x5, x1, x17
eor	x24, x16, x5
lsl	w8, w12, #15
ldr	x17, [sp, #0x20]
bic	x16, x17, x2
eor	x16, x16, x28
str	x16, [sp, #0x40]
bic	x12, x4, x13
stur	x12, [x29, #-0x28]
eor	x13, x3, x8
eor	x13, x12, x13
bic	x5, x30, x11
eor	x16, x5, x16
eor	x13, x13, x16
bic	x12, x26, x0
eor	x16, x12, x15
bic	x12, x19, x27
eor	x12, x12, x9
stur	x12, [x29, #-0x50]
eor	x12, x16, x12
eor	x12, x13, x12
bic	x0, x11, x8
ror	x11, x14, #0x36
mov	w14, w11
bic	x11, x3, x10
eor	x3, x11, x22
str	x3, [sp, #0x50]
bic	x11, x28, x6
ldr	x2, [sp, #0x48]
eor	x13, x11, x2
bic	x11, x15, x23
eor	x28, x11, x25
eor	x11, x3, x13
eor	x15, x11, x28
bic	x8, x8, x14
eor	x11, x8, x7
bic	x8, x9, x20
ldr	x3, [sp, #0x38]
eor	x27, x8, x3
eor	x8, x27, x11
eor	x9, x15, x8
bic	x8, x10, x22
mov	x10, #-0x7fffffff80000000
movk	x10, #0xa
eor	x10, x4, x10
eor	x10, x10, x8
bic	x8, x6, x2
eor	x4, x8, x17
bic	x8, x23, x25
eor	x15, x8, x26
eor	x26, x0, x14
bic	x8, x14, x7
eor	x6, x8, x30
bic	x8, x20, x3
eor	x25, x8, x19
eor	x8, x10, x6
mov	x2, x10
eor	x8, x8, x4
eor	x10, x25, x15
eor	x17, x8, x10
ror	x8, x12, #0x3f
mov	w8, w8
eor	x8, x8, x9
lsl	w9, w9, #1
ldur	x14, [x29, #-0x48]
eor	x10, x9, x14
lsl	w9, w14, #1
eor	x0, x24, x26
eor	x14, x9, x0
lsl	w9, w0, #1
eor	x9, x9, x17
ror	x17, x17, #0x3f
mov	w17, w17
eor	x12, x17, x12
eor	w17, w14, w5
lsl	w0, w17, #21
str	x0, [sp, #0x48]
eor	x17, x8, x1
lsr	x23, x17, #21
eor	x13, x9, x13
ubfx	x7, x13, #20, #32
bic	x13, x0, x23
eor	x13, x13, x7
stur	x13, [x29, #-0x48]
eor	x11, x9, x11
ubfx	x17, x11, #19, #32
str	x17, [sp, #0x20]
eor	w11, w10, w15
lsl	w15, w11, #3
str	x15, [sp, #0x58]
ldur	x11, [x29, #-0x38]
eor	x11, x12, x11
ror	x11, x11, #0x2c
mov	w0, w11
bic	x11, x17, x15
eor	x17, x11, x0
mov	x19, x0
stur	x17, [x29, #-0x38]
ldur	x11, [x29, #-0x40]
eor	x11, x12, x11
ror	x11, x11, #0x38
mov	w20, w11
eor	w11, w14, w16
lsl	w15, w11, #25
str	x15, [sp, #0x38]
ldur	x11, [x29, #-0x30]
eor	w11, w8, w11
lsl	w22, w11, #6
bic	x11, x20, x15
eor	x15, x11, x22
stur	x15, [x29, #-0x40]
eor	x11, x13, x17
eor	x16, x11, x15
eor	w11, w8, w26
lsl	w5, w11, #15
eor	x17, x9, x28
ror	x17, x17, #0x36
mov	w24, w17
eor	x17, x10, x4
lsr	x26, x17, #28
bic	x17, x5, x24
eor	x15, x17, x26
stur	x15, [x29, #-0x30]
eor	x17, x10, x6
lsr	x3, x17, #23
ldur	x11, [x29, #-0x20]
eor	x1, x12, x11
ubfx	x28, x1, #25, #32
ldr	x11, [sp, #0x40]
eor	x1, x14, x11
lsr	x30, x1, #9
bic	x1, x3, x28
eor	x11, x1, x30
stur	x11, [x29, #-0x20]
eor	x1, x11, x15
eor	x11, x16, x1
str	x11, [sp, #0x28]
ldr	x11, [sp, #0x60]
eor	x1, x8, x11
ldur	x11, [x29, #-0x58]
eor	x4, x8, x11
eor	x6, x9, x27
ldr	x8, [sp, #0x50]
eor	x27, x9, x8
eor	x2, x10, x2
eor	w25, w10, w25
ldp	x9, x8, [x29, #-0x18]
eor	x16, x12, x9
eor	x11, x12, x8
ldur	x8, [x29, #-0x28]
eor	x8, x14, x8
ldur	x9, [x29, #-0x50]
eor	x15, x14, x9
ror	x8, x8, #0x24
mov	w0, w8
lsr	x13, x1, #3
mov	x1, x19
bic	x9, x19, x0
eor	x10, x9, x13
stur	x10, [x29, #-0x28]
ror	x9, x6, #0x3e
mov	w17, w9
lsr	x4, x4, #2
bic	x14, x30, x4
eor	x8, x14, x17
stur	x8, [x29, #-0x18]
ror	x14, x16, #0x32
mov	w12, w14
bic	x14, x7, x2
eor	x9, x14, x12
stur	x9, [x29, #-0x58]
eor	x14, x8, x9
eor	x6, x10, x14
ror	x14, x27, #0x3f
mov	w27, w14
lsl	w16, w25, #18
bic	x14, x22, x27
eor	x8, x14, x16
str	x8, [sp, #0x30]
ror	x14, x11, #0x25
mov	w14, w14
lsr	x10, x15, #8
bic	x15, x26, x14
eor	x15, x15, x10
stur	x15, [x29, #-0x10]
eor	x15, x15, x8
eor	x19, x6, x15
bic	x15, x23, x7
mov	x6, #-0x7fffffff80000000
movk	x6, #0x8081
eor	x6, x2, x6
eor	x15, x6, x15
bic	x6, x0, x13
ldr	x11, [sp, #0x20]
eor	x8, x6, x11
str	x8, [sp, #0x18]
bic	x6, x2, x12
ldr	x9, [sp, #0x48]
eor	x2, x9, x5
eor	x2, x6, x2
bic	x7, x14, x10
eor	x7, x7, x8
bic	x25, x14, x10
stur	x25, [x29, #-0x50]
eor	x2, x2, x7
bic	x7, x27, x16
eor	x7, x7, x20
bic	x25, x4, x17
eor	x8, x25, x3
str	x8, [sp, #0x40]
eor	x25, x7, x8
eor	x2, x2, x25
bic	x16, x16, x20
bic	x9, x12, x9
eor	x23, x9, x23
bic	x9, x13, x11
bic	x8, x10, x5
bic	x10, x17, x3
ldr	x17, [sp, #0x38]
eor	x11, x16, x17
ldr	x5, [sp, #0x58]
eor	x9, x9, x5
eor	x12, x10, x28
str	x12, [sp, #0x10]
eor	x10, x23, x9
eor	x13, x11, x12
eor	x16, x10, x13
bic	x10, x5, x1
eor	x12, x10, x0
bic	x10, x17, x22
eor	x5, x10, x27
eor	x10, x8, x24
bic	x8, x24, x26
eor	x13, x8, x14
str	x13, [sp, #0x60]
bic	x8, x28, x30
eor	x14, x8, x4
str	x14, [sp, #0x50]
eor	x8, x15, x13
eor	x8, x8, x12
eor	x13, x14, x5
eor	x8, x8, x13
ror	x13, x2, #0x3f
mov	w13, w13
ldr	x14, [sp, #0x28]
eor	x13, x13, x14
lsl	w14, w14, #1
eor	x26, x14, x19
eor	x3, x26, x15
eor	x11, x13, x11
lsr	x4, x11, #21
str	x4, [sp, #0x48]
eor	x14, x16, x10
lsl	w11, w14, #1
eor	x11, x11, x8
ldur	x15, [x29, #-0x38]
eor	x15, x11, x15
ubfx	x16, x15, #20, #32
str	x16, [sp, #0x38]
mov	x15, #0x8002
movk	x15, #0x8000, lsl #48
add	x15, x15, #0x7e
eor	x15, x3, x15
bic	x16, x4, x16
eor	x25, x15, x16
stur	x25, [x29, #-0x38]
ror	x8, x8, #0x3f
mov	w8, w8
eor	x28, x8, x2
lsl	w8, w19, #1
eor	x8, x8, x14
eor	w14, w26, w5
lsl	w16, w14, #3
str	x16, [sp, #0x28]
ldur	x14, [x29, #-0x28]
eor	x14, x28, x14
ror	x14, x14, #0x2c
eor	x15, x8, x6
ror	x15, x15, #0x24
mov	w0, w14
mov	w19, w15
bic	x14, x16, x0
mov	x15, x0
eor	x1, x14, x19
stur	x1, [x29, #-0x28]
eor	w14, w8, w7
lsl	w14, w14, #25
str	x14, [sp, #0x20]
eor	w9, w13, w9
lsl	w27, w9, #6
ldur	x9, [x29, #-0x48]
eor	x9, x11, x9
ror	x9, x9, #0x3f
mov	w16, w9
bic	x9, x14, x27
eor	x14, x9, x16
str	x14, [sp, #0x58]
ldur	x9, [x29, #-0x40]
eor	x9, x11, x9
ror	x9, x9, #0x36
mov	w22, w9
eor	x9, x26, x12
lsr	x24, x9, #28
ldur	x9, [x29, #-0x58]
eor	x9, x28, x9
ror	x9, x9, #0x25
mov	w7, w9
bic	x9, x22, x24
eor	x12, x9, x7
stur	x12, [x29, #-0x48]
ldr	x9, [sp, #0x30]
eor	x9, x28, x9
ubfx	x20, x9, #25, #32
ldr	x9, [sp, #0x18]
eor	x9, x8, x9
lsr	x30, x9, #9
eor	x9, x13, x23
lsr	x0, x9, #2
bic	x9, x20, x30
eor	x2, x9, x0
stur	x2, [x29, #-0x58]
eor	x9, x25, x12
eor	x9, x9, x1
eor	x12, x2, x14
eor	x9, x9, x12
str	x9, [sp, #0x30]
eor	w9, w13, w10
ldr	x10, [sp, #0x10]
eor	x10, x13, x10
ldr	x12, [sp, #0x40]
eor	x12, x8, x12
ldur	x13, [x29, #-0x50]
eor	w8, w8, w13
lsr	x4, x12, #8
lsl	w6, w9, #15
lsr	x5, x10, #3
ldur	x9, [x29, #-0x30]
eor	x9, x11, x9
ubfx	x17, x9, #19, #32
bic	x10, x19, x5
eor	x13, x10, x17
stur	x13, [x29, #-0x30]
ldur	x10, [x29, #-0x18]
eor	x10, x28, x10
ror	x10, x10, #0x32
mov	w12, w10
lsl	w10, w8, #21
bic	x1, x3, x12
eor	x8, x10, x6
eor	x8, x1, x8
bic	x1, x3, x12
mov	x9, x3
stur	x1, [x29, #-0x40]
bic	x25, x7, x4
eor	x13, x25, x13
eor	x2, x8, x13
ldur	x8, [x29, #-0x10]
eor	x8, x28, x8
ldur	x1, [x29, #-0x20]
eor	x11, x11, x1
ldr	x13, [sp, #0x50]
eor	w1, w26, w13
ldr	x13, [sp, #0x60]
eor	x28, x26, x13
ror	x8, x8, #0x38
lsl	w1, w1, #18
mov	w3, w8
bic	x8, x16, x1
eor	x26, x8, x3
ror	x8, x11, #0x3e
mov	w11, w8
lsr	x14, x28, #23
bic	x28, x0, x11
eor	x8, x28, x14
stur	x8, [x29, #-0x50]
eor	x28, x26, x8
eor	x2, x2, x28
bic	x0, x30, x0
eor	x28, x0, x11
bic	x0, x15, x19
eor	x8, x0, x5
str	x8, [sp, #0x50]
ldr	x13, [sp, #0x38]
bic	x0, x13, x9
eor	x0, x0, x12
str	x0, [sp, #0x60]
eor	x0, x28, x0
eor	x0, x8, x0
bic	x16, x27, x16
eor	x8, x16, x1
stur	x8, [x29, #-0x20]
bic	x16, x24, x7
eor	x16, x16, x4
eor	x7, x16, x8
eor	x23, x0, x7
bic	x12, x12, x10
ldr	x7, [sp, #0x48]
eor	x0, x12, x7
bic	x12, x5, x17
ldp	x19, x9, [sp, #0x20]
eor	x8, x12, x9
str	x8, [sp, #0x40]
bic	x12, x1, x3
eor	x1, x12, x19
bic	x11, x11, x14
eor	x12, x11, x20
eor	x11, x0, x8
mov	x5, x0
eor	x0, x1, x12
eor	x11, x11, x0
bic	x10, x10, x7
eor	x13, x10, x13
bic	x9, x17, x9
eor	x0, x9, x15
bic	x9, x3, x19
eor	x7, x9, x27
bic	x9, x4, x6
eor	x27, x9, x22
bic	x9, x6, x22
eor	x4, x9, x24
bic	x8, x14, x20
eor	x10, x8, x30
eor	x8, x13, x0
mov	x6, x13
eor	x8, x8, x7
eor	x9, x10, x4
eor	x8, x8, x9
eor	x11, x11, x27
lsl	w9, w23, #1
eor	x9, x9, x11
lsl	w11, w11, #1
ldr	x13, [sp, #0x30]
eor	x17, x11, x13
ror	x11, x13, #0x3f
mov	w11, w11
eor	x15, x11, x2
ror	x11, x2, #0x3f
mov	w11, w11
eor	x30, x11, x8
lsl	w8, w8, #1
eor	x8, x8, x23
eor	x11, x15, x28
ror	x11, x11, #0x32
mov	w14, w11
eor	w11, w9, w25
lsl	w13, w11, #21
str	x13, [sp, #0x48]
eor	x11, x30, x1
lsr	x2, x11, #21
bic	x11, x14, x13
eor	x3, x11, x2
stp	x14, x3, [sp, #0x28]
eor	x11, x30, x12
lsr	x24, x11, #3
eor	x11, x17, x4
ubfx	x12, x11, #19, #32
str	x12, [sp, #0x38]
ldr	x11, [sp, #0x58]
eor	w11, w8, w11
lsl	w13, w11, #3
stp	x13, x2, [sp, #0x10]
bic	x11, x24, x12
eor	x13, x11, x13
ldur	x11, [x29, #-0x58]
eor	w11, w8, w11
eor	x12, x15, x16
ror	x12, x12, #0x38
lsl	w20, w11, #18
mov	w22, w12
eor	w11, w9, w26
lsl	w23, w11, #25
bic	x11, x20, x22
eor	x12, x11, x23
stp	x12, x13, [x29, #-0x18]
eor	x10, x17, x10
ror	x10, x10, #0x3e
mov	w25, w10
ldur	x10, [x29, #-0x48]
eor	x10, x8, x10
lsr	x28, x10, #23
ldur	x10, [x29, #-0x20]
eor	x10, x15, x10
ubfx	x1, x10, #25, #32
bic	x11, x25, x28
eor	x10, x11, x1
stur	x10, [x29, #-0x20]
eor	x11, x3, x13
eor	x12, x12, x10
eor	x10, x11, x12
str	x10, [sp, #0x20]
ldur	x10, [x29, #-0x38]
eor	x4, x8, x10
eor	x12, x17, x0
ubfx	x19, x12, #20, #32
mov	w10, #-0x7fffffff
eor	x13, x4, x10
bic	x16, x2, x19
eor	x3, x13, x16
eor	x13, x17, x7
eor	x12, x17, x6
ldur	x10, [x29, #-0x28]
eor	x17, x8, x10
ldr	x8, [sp, #0x50]
eor	x0, x15, x8
ldr	x8, [sp, #0x60]
eor	x10, x15, x8
ldur	x8, [x29, #-0x50]
eor	x26, x9, x8
ldur	x8, [x29, #-0x40]
eor	x15, x9, x8
ldur	x8, [x29, #-0x30]
eor	x11, x9, x8
eor	w6, w30, w27
ldr	x8, [sp, #0x40]
eor	w2, w30, w8
eor	x27, x30, x5
ror	x8, x13, #0x36
mov	w14, w8
ror	x13, x0, #0x2c
mov	w0, w13
ror	x13, x15, #0x24
mov	w9, w13
ldr	x5, [sp, #0x10]
bic	x13, x5, x0
eor	x16, x13, x9
stur	x16, [x29, #-0x38]
lsl	w2, w2, #6
ror	x13, x12, #0x3f
mov	w12, w13
bic	x13, x23, x2
eor	x7, x13, x12
str	x7, [sp, #0x60]
lsr	x30, x17, #28
ror	x13, x10, #0x25
mov	w8, w13
bic	x13, x14, x30
eor	x17, x13, x8
stur	x17, [x29, #-0x50]
lsr	x11, x11, #9
lsr	x10, x27, #2
bic	x13, x1, x11
eor	x15, x13, x10
stur	x15, [x29, #-0x28]
eor	x13, x3, x17
mov	x17, x3
eor	x13, x13, x16
eor	x15, x15, x7
eor	x15, x13, x15
lsr	x7, x26, #8
bic	x13, x28, x1
eor	x1, x13, x11
bic	x13, x0, x9
eor	x27, x13, x24
bic	x11, x11, x10
eor	x26, x11, x25
bic	x11, x19, x4
ldr	x3, [sp, #0x28]
eor	x11, x11, x3
stur	x11, [x29, #-0x40]
eor	x11, x26, x11
eor	x11, x27, x11
bic	x13, x2, x12
eor	x16, x13, x20
str	x16, [sp, #0x58]
bic	x13, x30, x8
eor	x13, x13, x7
stur	x13, [x29, #-0x30]
eor	x13, x13, x16
eor	x11, x11, x13
bic	x9, x9, x24
bic	x13, x4, x3
lsl	w3, w6, #15
ldr	x6, [sp, #0x38]
eor	x9, x9, x6
bic	x16, x8, x7
stur	x16, [x29, #-0x48]
ldr	x4, [sp, #0x48]
eor	x8, x4, x3
eor	x8, x13, x8
eor	x16, x16, x9
eor	x8, x8, x16
bic	x12, x12, x20
bic	x10, x10, x25
eor	x16, x10, x28
eor	x10, x12, x22
stur	x10, [x29, #-0x58]
eor	x10, x10, x16
eor	x12, x8, x10
ldr	x8, [sp, #0x18]
bic	x8, x4, x8
eor	x4, x8, x19
bic	x8, x6, x5
eor	x0, x8, x0
bic	x8, x22, x23
eor	x28, x8, x2
bic	x8, x7, x3
eor	x25, x8, x14
bic	x8, x3, x14
eor	x23, x8, x30
ldr	x8, [sp, #0x20]
eor	x8, x8, x25
lsl	w10, w11, #1
eor	x6, x10, x8
lsl	w8, w8, #1
eor	x24, x8, x15
eor	x8, x24, x1
ror	x8, x8, #0x3e
eor	x10, x4, x0
mov	x5, x4
eor	x10, x10, x28
eor	x14, x1, x23
eor	x14, x10, x14
mov	w10, w8
eor	x8, x6, x9
lsr	x2, x8, #9
ror	x8, x12, #0x3f
mov	w8, w8
eor	x8, x8, x14
ldr	x9, [sp, #0x30]
eor	x9, x8, x9
lsr	x4, x9, #2
bic	x9, x2, x4
eor	x9, x9, x10
ldr	x1, [x29, #0x18]
str	x9, [x1, #0xc0]
lsl	w9, w14, #1
eor	x30, x9, x11
ror	x9, x15, #0x3f
mov	w9, w9
eor	x9, x9, x12
eor	x11, x6, x13
ror	x11, x11, #0x24
mov	w11, w11
eor	x12, x24, x0
ubfx	x22, x12, #20, #32
eor	x20, x30, x17
eor	x12, x9, x26
ror	x12, x12, #0x32
mov	w26, w12
bic	x12, x22, x20
eor	x12, x12, x26
eor	x13, x9, x27
ror	x13, x13, #0x2c
mov	w13, w13
ldr	x14, [sp, #0x60]
eor	w14, w30, w14
lsl	w3, w14, #3
bic	x14, x3, x13
eor	x0, x14, x11
mov	x27, x1
str	x12, [x1, #0x20]
ldur	x12, [x29, #-0x50]
eor	x12, x30, x12
lsr	x12, x12, #23
ldr	x14, [sp, #0x58]
eor	x14, x9, x14
ubfx	x14, x14, #25, #32
bic	x15, x10, x12
eor	x15, x15, x14
bic	x10, x4, x10
eor	x10, x10, x12
stp	x15, x10, [x1, #0xb0]
eor	x10, x24, x28
ror	x10, x10, #0x36
mov	w1, w10
ldur	x10, [x29, #-0x38]
eor	x10, x30, x10
lsr	x10, x10, #28
eor	x15, x6, x16
lsr	x16, x15, #8
eor	w15, w8, w25
lsl	w17, w15, #15
bic	x15, x16, x17
eor	x15, x15, x1
bic	x7, x17, x1
eor	x7, x7, x10
stp	x7, x15, [x27, #0x80]
ldur	x15, [x29, #-0x20]
eor	x7, x8, x15
ldp	x15, x19, [x29, #-0x18]
eor	x15, x8, x15
eor	w8, w8, w19
eor	x19, x24, x23
eor	x5, x24, x5
bic	x1, x1, x10
ldur	x23, [x29, #-0x40]
eor	x23, x9, x23
ror	x23, x23, #0x25
mov	w23, w23
eor	x1, x1, x23
lsl	w8, w8, #6
ror	x5, x5, #0x3f
mov	w5, w5
ldur	x24, [x29, #-0x28]
eor	w24, w30, w24
bic	x25, x8, x5
lsl	w24, w24, #18
eor	x25, x25, x24
stp	x25, x1, [x27, #0x70]
ldur	x1, [x29, #-0x30]
eor	x9, x9, x1
ldur	x1, [x29, #-0x48]
eor	w1, w6, w1
ror	x9, x9, #0x38
mov	w9, w9
ldur	x25, [x29, #-0x58]
eor	w6, w6, w25
lsl	w6, w6, #25
bic	x25, x9, x6
eor	x25, x25, x8
bic	x8, x6, x8
eor	x8, x8, x5
stp	x8, x25, [x27, #0x50]
lsr	x7, x7, #3
bic	x8, x11, x7
ubfx	x19, x19, #19, #32
eor	x8, x8, x19
bic	x11, x13, x11
eor	x11, x11, x7
stp	x8, x11, [x27, #0x40]
bic	x8, x7, x19
eor	x8, x8, x3
bic	x11, x19, x3
eor	x11, x11, x13
stp	x11, x8, [x27, #0x30]
bic	x8, x14, x2
eor	x8, x8, x4
bic	x11, x12, x14
eor	x11, x11, x2
stp	x8, x11, [x27, #0xa0]
bic	x8, x23, x16
eor	x8, x8, x17
bic	x10, x10, x23
eor	x10, x10, x16
stp	x8, x10, [x27, #0x90]
bic	x8, x5, x24
eor	x8, x8, x9
bic	x9, x24, x9
eor	x9, x9, x6
stp	x9, x8, [x27, #0x60]
lsl	w8, w1, #21
lsr	x9, x15, #21
str	x0, [x27, #0x28]
bic	x10, x26, x8
eor	x10, x10, x9
bic	x11, x20, x26
eor	x11, x11, x8
stp	x10, x11, [x27, #0x10]
bic	x8, x8, x9
eor	x8, x8, x22
bic	x9, x9, x22
mov	x10, #-0x7fffffff80000000
movk	x10, #0x8081
sub	x10, x10, #0x79
eor	x10, x20, x10
eor	x9, x10, x9
stp	x9, x8, [x27]
ldp	x20, x19, [sp, #0x110]
ldp	x23, x22, [sp, #0x100]
ldp	x25, x24, [sp, #0xf0]
ldp	x27, x26, [sp, #0xe0]
ldr	x28, [sp, #0xd0]
ldp	x29, x30, [sp, #0xc0]
add	sp, sp, #0x120
ret
9: brk #1
