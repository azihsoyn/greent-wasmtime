.text
.p2align 6
.globl _orig
_orig:
sub	sp, sp, #0x60
stp	x29, x30, [sp, #0x50]
add	x29, sp, #0x50
ldur	x16, [x2, #0x8]
ldur	x16, [x16, #0x10]
cmp	sp, x16
b.lo 9f
stp	x27, x28, [sp, #0x40]
stp	x25, x26, [sp, #0x30]
stp	x23, x24, [sp, #0x20]
stp	x21, x22, [sp, #0x10]
stp	x19, x20, [sp]
sub	sp, sp, #0x1b0
ldr	x20, [x2, #0x38]
add	x14, x20, w4, uxtw
str	x20, [sp, #0x1a8]
ldr	x21, [x14, #0x40]
ldr	x12, [x14, #0x18]
ldr	x2, [x14, #0x68]
ldr	x24, [x14, #0x90]
ldr	x1, [x14, #0xb8]
ldr	x19, [x14, #0x30]
stp	x19, x21, [sp, #0x20]
ldr	x22, [x14, #0x8]
ldr	x8, [x14, #0x58]
ldr	x15, [x14, #0x80]
ldr	x0, [x14, #0xa8]
ldr	x7, [x14, #0xb0]
ldr	x26, [x14, #0x38]
stp	x26, x22, [sp, #0x10]
ldr	x11, [x14, #0x10]
stur	x11, [sp, #0x8]
ldr	x27, [x14, #0x60]
mov	x3, #0x88
str	x3, [sp, #0x198]
ldr	x6, [x14, #0x88]
ldr	x23, [x14, #0x28]
ldr	x9, [x20, w4, uxtw]
stur	x4, [sp]
str	x9, [sp, #0x118]
ldr	x20, [x14, #0x50]
ldr	x11, [x14, #0x78]
ldr	x3, [x14, #0xa0]
ldr	x28, [x14, #0x48]
ldr	x5, [x14, #0x20]
ldr	x9, [x14, #0x70]
ldr	x13, [x14, #0x98]
ldr	x10, [x14, #0xc0]
str	x14, [sp, #0x1a0]
eor	x14, x21, x12
eor	x4, x14, x2
eor	x4, x4, x24
eor	x14, x4, x1
ror	x4, x14, #0x3f
mov	w4, w4
eor	x22, x19, x22
eor	x19, x22, x8
eor	x19, x19, x15
eor	x19, x19, x0
eor	x25, x4, x19
eor	x4, x25, x7
ubfx	x4, x4, #3, #32
ldur	x22, [sp, #0x8]
eor	x26, x26, x22
eor	x21, x26, x27
eor	x21, x21, x6
eor	x21, x21, x7
ror	x7, x21, #0x3f
mov	w7, w7
ldr	x22, [sp, #0x118]
eor	x26, x23, x22
eor	x22, x26, x20
eor	x22, x22, x11
eor	x22, x22, x3
eor	x7, x7, x22
eor	x15, x7, x15
ubfx	x15, x15, #19, #32
bic	x26, x4, x15
stp	x15, x4, [sp, #0x108]
eor	x4, x28, x5
eor	x4, x4, x9
eor	x4, x4, x13
eor	x15, x4, x10
ror	x4, x19, #0x3f
mov	w4, w4
eor	x19, x15, x4
eor	x4, x19, x20
ror	x4, x4, #0x3d
mov	w20, w4
eor	x4, x26, x20
str	x20, [sp, #0x100]
eor	x0, x7, x0
ror	x0, x0, #0x3e
mov	w20, w0
eor	x0, x19, x11
ubfx	x11, x0, #23, #32
bic	x0, x20, x11
stp	x11, x20, [sp, #0xe8]
ror	x11, x22, #0x3f
mov	w11, w11
eor	x14, x14, x11
eor	x9, x14, x9
ubfx	x11, x9, #25, #32
eor	x9, x0, x11
eor	x0, x4, x9
stur	x9, [sp, #0xe0]
stur	x4, [sp, #0xf8]
ror	x4, x15, #0x3f
mov	w4, w4
eor	x9, x4, x21
eor	x2, x9, x2
ror	x2, x2, #0x27
mov	w22, w2
stur	x22, [sp, #0xd8]
mov	x21, x22
eor	x2, x19, x3
ror	x2, x2, #0x2e
mov	w3, w2
eor	x2, x14, x13
ror	x2, x2, #0x38
mov	w26, w2
bic	x2, x3, x26
eor	x15, x22, x2
eor	x0, x0, x15
stp	x15, x26, [sp, #0xc8]
eor	x2, x14, x10
ror	x2, x2, #0x32
mov	w2, w2
eor	x4, x9, x24
ror	x4, x4, #0x2b
mov	w10, w4
bic	x4, x2, x10
stur	x10, [sp, #0xc0]
eor	x10, x25, x27
ubfx	x26, x10, #21, #32
eor	x4, x4, x26
eor	x0, x0, x4
stp	x4, x26, [sp, #0xb0]
eor	x1, x9, x1
ubfx	x15, x1, #8, #32
eor	x1, x25, x6
ror	x1, x1, #0x31
mov	w6, w1
bic	x1, x15, x6
eor	x4, x7, x8
ror	x4, x4, #0x36
mov	w10, w4
eor	x13, x1, x10
eor	x1, x0, x13
stur	x13, [sp, #0xa8]
lsl	w22, w1, #1
eor	x0, x9, x12
ror	x0, x0, #0x24
mov	w0, w0
eor	x4, x14, x28
ror	x4, x4, #0x2c
mov	w12, w4
ldr	x4, [sp, #0x100]
bic	x4, x4, x12
eor	x24, x0, x4
stur	x24, [sp, #0xa0]
eor	x4, x19, x23
ubfx	x23, x4, #28, #32
bic	x4, x10, x23
eor	x5, x14, x5
ror	x5, x5, #0x25
mov	w14, w5
eor	x5, x4, x14
eor	x4, x24, x5
stur	x5, [sp, #0x98]
ldr	x5, [sp, #0x118]
eor	x20, x19, x5
ldur	x19, [sp, #0x20]
eor	x5, x7, x19
ubfx	x13, x5, #20, #32
bic	x5, x26, x13
eor	x5, x20, x5
eor	x28, x5, #0x1
eor	x5, x4, x28
ldur	x4, [sp, #0x10]
stur	x28, [sp, #0x90]
eor	x4, x25, x4
ror	x4, x4, #0x3a
mov	w4, w4
bic	x8, x21, x4
ldur	x19, [sp, #0x18]
eor	x7, x7, x19
ror	x7, x7, #0x3f
mov	w21, w7
eor	x8, x8, x21
eor	x5, x5, x8
ldur	x7, [sp, #0x28]
stur	x8, [sp, #0x88]
eor	x7, x9, x7
ubfx	x7, x7, #9, #32
bic	x8, x11, x7
ldur	x9, [sp, #0x8]
eor	x9, x25, x9
ubfx	x9, x9, #2, #32
eor	x8, x8, x9
eor	x25, x5, x8
stur	x8, [sp, #0x80]
eor	x5, x22, x25
ldur	x24, [sp, #0xe8]
stur	x5, [sp, #0x78]
bic	x5, x24, x11
eor	x22, x7, x5
ldur	x5, [sp, #0x78]
eor	x8, x5, x22
ror	x5, x8, #0x3e
mov	w5, w5
stur	x5, [sp, #0x70]
bic	x5, x4, x21
eor	x5, x5, x3
bic	x8, x13, x20
eor	x28, x8, x2
eor	x8, x5, x28
stur	x5, [sp, #0x68]
bic	x5, x23, x14
eor	x5, x15, x5
eor	x8, x8, x5
stur	x5, [sp, #0x60]
bic	x5, x12, x0
ldr	x26, [sp, #0x110]
eor	x5, x5, x26
eor	x8, x8, x5
bic	x7, x7, x9
ldur	x11, [sp, #0xf0]
eor	x7, x7, x11
eor	x8, x8, x7
lsl	w19, w8, #1
eor	x1, x19, x1
bic	x0, x0, x26
ldr	x26, [sp, #0x108]
eor	x19, x0, x26
eor	x0, x1, x19
lsr	x0, x0, #9
stur	x0, [sp, #0x58]
bic	x0, x20, x2
ldur	x27, [sp, #0xc0]
eor	x0, x27, x0
bic	x2, x21, x3
ldur	x3, [sp, #0xd0]
eor	x20, x2, x3
eor	x2, x0, x20
stur	x20, [sp, #0x50]
bic	x9, x9, x11
eor	x20, x9, x24
eor	x2, x2, x20
eor	x2, x2, x19
bic	x9, x14, x15
eor	x11, x9, x6
eor	x9, x2, x11
ror	x2, x9, #0x3f
mov	w15, w2
bic	x2, x6, x10
eor	x21, x2, x23
ldr	x2, [sp, #0x100]
bic	x2, x26, x2
eor	x2, x2, x12
eor	x6, x21, x2
eor	x6, x6, x22
ldur	x19, [sp, #0xb8]
bic	x10, x27, x19
eor	x14, x10, x13
eor	x6, x6, x14
ldur	x22, [sp, #0xd8]
bic	x3, x3, x22
eor	x3, x3, x4
eor	x4, x6, x3
eor	x12, x15, x4
ldur	x6, [sp, #0xb0]
eor	x6, x12, x6
lsr	x22, x6, #2
ldur	x13, [sp, #0x58]
bic	x10, x13, x22
ldur	x6, [sp, #0x70]
eor	x27, x6, x10
stp	x27, x22, [sp, #0x40]
lsl	w4, w4, #1
eor	x10, x4, x8
ldur	x24, [sp, #0xa0]
eor	x4, x10, x24
lsr	x22, x4, #28
ror	x4, x25, #0x3f
mov	w4, w4
eor	x15, x4, x9
eor	x4, x15, x28
ror	x4, x4, #0x25
mov	w28, w4
bic	x4, x22, x28
stp	x28, x22, [sp, #0x30]
eor	x6, x1, x20
lsr	x23, x6, #8
eor	x13, x4, x23
eor	x4, x27, x13
eor	x5, x15, x5
ror	x5, x5, #0x2c
mov	w5, w5
stp	x5, x13, [sp, #0x20]
eor	x0, x1, x0
ror	x0, x0, #0x24
mov	w25, w0
bic	x0, x5, x25
ldur	x5, [sp, #0xe0]
eor	x5, x12, x5
lsr	x13, x5, #3
eor	x0, x0, x13
eor	x5, x4, x0
stur	x0, [sp, #0x18]
ldur	x0, [sp, #0x78]
eor	x2, x0, x2
ubfx	x27, x2, #20, #32
ldur	x28, [sp, #0x90]
eor	x2, x10, x28
bic	x6, x27, x2
eor	x4, x15, x7
ror	x4, x4, #0x32
mov	w4, w4
eor	x7, x6, x4
eor	x5, x5, x7
stur	x7, [sp, #0x10]
ldur	x7, [sp, #0xf8]
eor	x6, x12, x7
lsl	w6, w6, #6
eor	x7, x0, x14
ror	x7, x7, #0x3f
mov	w7, w7
bic	x8, x6, x7
ldur	x20, [sp, #0x80]
eor	x9, x10, x20
lsl	w14, w9, #18
eor	x8, x8, x14
eor	x22, x5, x8
stur	x8, [sp, #0x8]
lsl	w24, w22, #1
eor	x5, x1, x11
lsl	w26, w5, #21
bic	x5, x4, x26
ldur	x8, [sp, #0xc8]
eor	x8, x12, x8
lsr	x8, x8, #21
eor	x20, x5, x8
stp	x20, x22, [sp, #0x188]
eor	x5, x0, x21
ubfx	x5, x5, #19, #32
bic	x9, x13, x5
ldur	x11, [sp, #0x88]
eor	x11, x10, x11
lsl	w11, w11, #3
eor	x9, x9, x11
eor	x19, x20, x9
ldur	x28, [sp, #0x60]
str	x9, [sp, #0x180]
eor	x9, x15, x28
ror	x9, x9, #0x38
mov	w20, w9
bic	x21, x14, x20
ldur	x9, [sp, #0x50]
eor	x1, x1, x9
lsl	w9, w1, #25
eor	x21, x21, x9
eor	x19, x19, x21
ldur	x1, [sp, #0xa8]
eor	x1, x12, x1
lsl	w1, w1, #15
bic	x12, x23, x1
eor	x0, x0, x3
ror	x0, x0, #0x36
mov	w0, w0
eor	x3, x12, x0
eor	x12, x19, x3
str	x3, [sp, #0x178]
ldur	x3, [sp, #0x98]
eor	x3, x10, x3
lsr	x3, x3, #23
ldur	x10, [sp, #0x70]
bic	x19, x10, x3
ldur	x22, [sp, #0x68]
eor	x15, x15, x22
ubfx	x22, x15, #25, #32
eor	x19, x19, x22
eor	x28, x12, x19
str	x19, [sp, #0x170]
eor	x15, x24, x28
ldur	x19, [sp, #0x30]
bic	x12, x19, x23
eor	x19, x15, x12
lsl	w19, w19, #21
str	x19, [sp, #0x168]
eor	x12, x1, x12
bic	x4, x2, x4
eor	x19, x26, x4
str	x4, [sp, #0x160]
eor	x4, x12, x19
bic	x12, x25, x13
eor	x12, x12, x5
eor	x4, x4, x12
str	x12, [sp, #0x158]
bic	x12, x7, x14
eor	x19, x12, x20
eor	x4, x4, x19
ldur	x14, [sp, #0x48]
bic	x10, x14, x10
eor	x12, x10, x3
eor	x4, x4, x12
str	x12, [sp, #0x150]
ror	x10, x4, #0x3f
mov	w10, w10
bic	x5, x5, x11
ldur	x24, [sp, #0x20]
eor	x5, x5, x24
bic	x3, x3, x22
ldur	x12, [sp, #0x58]
eor	x3, x3, x12
eor	x13, x5, x3
str	x3, [sp, #0x148]
bic	x3, x26, x8
eor	x23, x3, x27
eor	x13, x13, x23
str	x23, [sp, #0x140]
bic	x3, x20, x9
eor	x26, x3, x6
eor	x13, x13, x26
bic	x3, x1, x0
ldur	x1, [sp, #0x38]
eor	x23, x3, x1
eor	x13, x13, x23
eor	x10, x10, x13
eor	x3, x10, x21
lsr	x20, x3, #21
ldr	x3, [sp, #0x168]
bic	x21, x3, x20
str	x20, [sp, #0x138]
lsl	w28, w28, #1
bic	x3, x11, x24
eor	x11, x3, x25
bic	x3, x22, x12
eor	x20, x3, x14
eor	x12, x11, x20
bic	x3, x8, x27
eor	x2, x2, x3
mov	x3, #0x8082
eor	x24, x2, x3
eor	x2, x12, x24
bic	x3, x9, x6
eor	x6, x3, x7
eor	x2, x2, x6
bic	x0, x0, x1
ldur	x1, [sp, #0x30]
eor	x1, x0, x1
eor	x0, x2, x1
eor	x14, x28, x0
eor	x2, x14, x5
ubfx	x7, x2, #20, #32
eor	x2, x21, x7
eor	x3, x14, x23
ubfx	x25, x3, #19, #32
lsl	w3, w13, #1
ldr	x22, [sp, #0x190]
eor	x27, x3, x22
eor	x3, x27, x6
lsl	w6, w3, #3
bic	x5, x25, x6
stp	x6, x25, [sp, #0x120]
ror	x0, x0, #0x3f
mov	w0, w0
eor	x0, x0, x4
ldur	x3, [sp, #0x18]
eor	x3, x0, x3
ror	x3, x3, #0x2c
mov	w23, w3
eor	x5, x5, x23
eor	x4, x2, x5
ldur	x13, [sp, #0x28]
stp	x5, x23, [sp, #0x110]
str	x2, [sp, #0x130]
eor	x2, x0, x13
ror	x2, x2, #0x38
mov	w13, w2
eor	x2, x15, x19
lsl	w5, w2, #25
bic	x2, x13, x5
str	x5, [sp, #0x108]
ldr	x5, [sp, #0x180]
eor	x3, x10, x5
lsl	w5, w3, #6
eor	x2, x2, x5
eor	x4, x4, x2
ldr	x12, [sp, #0x178]
stp	x2, x5, [sp, #0xf8]
eor	x2, x10, x12
lsl	w9, w2, #15
eor	x2, x14, x26
ror	x2, x2, #0x36
mov	w2, w2
bic	x5, x9, x2
stur	x2, [sp, #0xf0]
eor	x2, x27, x11
lsr	x2, x2, #28
eor	x11, x5, x2
eor	x4, x4, x11
stur	x11, [sp, #0xe8]
eor	x1, x27, x1
lsr	x8, x1, #23
ldur	x1, [sp, #0x8]
eor	x1, x0, x1
ubfx	x28, x1, #25, #32
bic	x1, x8, x28
ldr	x25, [sp, #0x158]
eor	x3, x15, x25
lsr	x6, x3, #9
eor	x1, x1, x6
eor	x19, x4, x1
stur	x1, [sp, #0xe0]
lsl	w1, w19, #1
ldr	x22, [sp, #0x160]
eor	x3, x15, x22
ror	x3, x3, #0x24
mov	w11, w3
bic	x4, x23, x11
ldr	x3, [sp, #0x170]
eor	x3, x10, x3
lsr	x12, x3, #3
eor	x22, x4, x12
ldr	x3, [sp, #0x148]
stur	x22, [sp, #0xd8]
eor	x3, x14, x3
ror	x3, x3, #0x3e
mov	w3, w3
ldr	x4, [sp, #0x188]
eor	x4, x10, x4
lsr	x10, x4, #2
bic	x4, x6, x10
eor	x5, x3, x4
eor	x4, x22, x5
stur	x5, [sp, #0xd0]
eor	x23, x27, x24
bic	x5, x7, x23
ldur	x21, [sp, #0x40]
eor	x21, x0, x21
ror	x21, x21, #0x32
mov	w24, w21
eor	x5, x5, x24
eor	x4, x4, x5
stur	x5, [sp, #0xc8]
ldr	x5, [sp, #0x140]
eor	x5, x14, x5
ror	x5, x5, #0x3f
mov	w22, w5
ldr	x14, [sp, #0x100]
bic	x5, x14, x22
eor	x14, x27, x20
lsl	w25, w14, #18
eor	x5, x5, x25
eor	x4, x4, x5
stur	x5, [sp, #0xc0]
ldur	x5, [sp, #0x10]
eor	x0, x0, x5
ror	x0, x0, #0x25
mov	w27, w0
bic	x0, x2, x27
ldr	x14, [sp, #0x150]
eor	x5, x15, x14
lsr	x21, x5, #8
eor	x0, x0, x21
eor	x26, x4, x0
stur	x0, [sp, #0xb8]
eor	x0, x1, x26
ldr	x4, [sp, #0x138]
stur	x0, [sp, #0xb0]
bic	x0, x4, x7
eor	x0, x23, x0
mov	x1, #0x808a
movk	x1, #0x8000, lsl #48
eor	x20, x0, x1
ldur	x0, [sp, #0xb0]
eor	x1, x0, x20
stur	x1, [sp, #0xa8]
bic	x1, x27, x21
eor	x0, x1, x9
stur	x1, [sp, #0xa0]
bic	x1, x11, x12
ldr	x5, [sp, #0x128]
eor	x1, x1, x5
eor	x0, x0, x1
stur	x1, [sp, #0x98]
bic	x1, x23, x24
ldr	x23, [sp, #0x168]
eor	x7, x1, x23
eor	x7, x0, x7
bic	x0, x22, x25
eor	x0, x0, x13
eor	x7, x7, x0
bic	x14, x10, x3
eor	x15, x14, x8
eor	x14, x7, x15
stur	x15, [sp, #0x90]
ror	x7, x14, #0x3f
mov	w7, w7
eor	x7, x7, x19
bic	x13, x25, x13
ldr	x25, [sp, #0x108]
eor	x13, x13, x25
eor	x15, x7, x13
lsr	x15, x15, #21
stur	x15, [sp, #0x88]
bic	x15, x24, x23
eor	x24, x15, x4
bic	x4, x12, x5
ldr	x5, [sp, #0x120]
eor	x19, x4, x5
eor	x4, x24, x19
eor	x4, x4, x13
bic	x12, x21, x9
ldur	x9, [sp, #0xf0]
eor	x13, x12, x9
eor	x4, x4, x13
bic	x3, x3, x8
eor	x8, x3, x28
eor	x3, x4, x8
lsl	w4, w3, #1
ldr	x23, [sp, #0x118]
bic	x5, x5, x23
eor	x23, x5, x11
eor	x11, x20, x23
ldr	x5, [sp, #0x100]
bic	x5, x25, x5
eor	x5, x5, x22
eor	x11, x11, x5
bic	x2, x9, x2
eor	x25, x2, x27
eor	x2, x11, x25
stur	x25, [sp, #0x80]
bic	x6, x28, x6
eor	x9, x6, x10
eor	x6, x2, x9
eor	x2, x4, x6
ldr	x11, [sp, #0x110]
eor	x4, x2, x11
ubfx	x4, x4, #20, #32
ldur	x21, [sp, #0x88]
bic	x10, x21, x4
ldur	x12, [sp, #0xa8]
stur	x4, [sp, #0x78]
eor	x4, x12, x10
mov	x10, #-0x7fffffff80000000
movk	x10, #0x8000
eor	x4, x4, x10
ldur	x28, [sp, #0xb0]
eor	x5, x28, x5
lsl	w10, w5, #3
stur	x10, [sp, #0x68]
ror	x5, x6, #0x3f
mov	w5, w5
eor	x27, x5, x14
ldur	x22, [sp, #0xd8]
eor	x5, x27, x22
ror	x5, x5, #0x2c
mov	w6, w5
bic	x5, x10, x6
stur	x6, [sp, #0x60]
lsl	w6, w26, #1
eor	x12, x6, x3
eor	x1, x12, x1
ror	x1, x1, #0x24
mov	w21, w1
eor	x3, x5, x21
eor	x1, x4, x3
stur	x4, [sp, #0x70]
eor	x0, x12, x0
lsl	w26, w0, #25
stp	x26, x3, [sp, #0x50]
eor	x0, x7, x19
lsl	w4, w0, #6
bic	x0, x26, x4
ldr	x14, [sp, #0x130]
eor	x3, x2, x14
ror	x3, x3, #0x3f
mov	w11, w3
eor	x10, x0, x11
eor	x0, x1, x10
ldur	x14, [sp, #0xf8]
stp	x10, x4, [sp, #0x40]
eor	x1, x2, x14
ror	x1, x1, #0x36
mov	w5, w1
stur	x5, [sp, #0x38]
eor	x1, x28, x23
lsr	x23, x1, #28
bic	x1, x5, x23
ldur	x3, [sp, #0xc8]
eor	x3, x27, x3
ror	x3, x3, #0x25
mov	w19, w3
eor	x3, x1, x19
eor	x0, x0, x3
ldur	x1, [sp, #0xc0]
stur	x3, [sp, #0x30]
eor	x1, x27, x1
ubfx	x3, x1, #25, #32
ldur	x20, [sp, #0x98]
stur	x3, [sp, #0x28]
eor	x1, x12, x20
lsr	x6, x1, #9
bic	x3, x3, x6
eor	x1, x7, x24
lsr	x1, x1, #2
eor	x24, x3, x1
eor	x0, x0, x24
ror	x3, x0, #0x3f
stp	x0, x24, [sp, #0x18]
mov	w14, w3
ldur	x25, [sp, #0x90]
eor	x0, x12, x25
lsr	x20, x0, #8
bic	x3, x19, x20
eor	x0, x7, x13
lsl	w10, w0, #15
eor	x0, x3, x10
stur	x3, [sp, #0x10]
eor	x3, x7, x8
lsr	x7, x3, #3
bic	x3, x21, x7
ldur	x4, [sp, #0xe8]
eor	x4, x2, x4
ubfx	x13, x4, #19, #32
eor	x25, x3, x13
eor	x0, x0, x25
ldur	x3, [sp, #0xd0]
stur	x25, [sp, #0x8]
eor	x3, x27, x3
ror	x3, x3, #0x32
mov	w3, w3
ldur	x26, [sp, #0xa8]
bic	x22, x26, x3
ldur	x15, [sp, #0xa0]
eor	x4, x12, x15
lsl	w24, w4, #21
eor	x4, x22, x24
eor	x4, x0, x4
eor	x0, x28, x9
lsl	w8, w0, #18
bic	x5, x11, x8
ldur	x0, [sp, #0xb8]
eor	x0, x27, x0
ror	x0, x0, #0x38
mov	w0, w0
eor	x5, x5, x0
eor	x4, x4, x5
str	x5, [sp, #0x190]
ldur	x5, [sp, #0xe0]
eor	x2, x2, x5
ror	x2, x2, #0x3e
mov	w2, w2
bic	x5, x1, x2
ldur	x25, [sp, #0x80]
eor	x9, x28, x25
lsr	x15, x9, #23
eor	x5, x5, x15
eor	x27, x4, x5
str	x5, [sp, #0x188]
eor	x14, x14, x27
ldur	x28, [sp, #0x60]
bic	x4, x28, x21
eor	x4, x4, x7
eor	x5, x14, x4
ror	x5, x5, #0x2c
mov	w5, w5
str	x5, [sp, #0x180]
bic	x1, x6, x1
eor	x21, x2, x1
eor	x1, x4, x21
ldur	x25, [sp, #0x78]
bic	x4, x25, x26
eor	x4, x4, x3
eor	x1, x1, x4
ldur	x26, [sp, #0x48]
str	x4, [sp, #0x178]
bic	x4, x26, x11
eor	x9, x4, x8
eor	x1, x1, x9
bic	x4, x23, x19
eor	x4, x4, x20
eor	x1, x1, x4
stp	x4, x9, [sp, #0x168]
lsl	w28, w1, #1
bic	x3, x3, x24
ldur	x5, [sp, #0x88]
eor	x19, x3, x5
bic	x3, x7, x13
ldur	x4, [sp, #0x68]
eor	x9, x3, x4
eor	x3, x19, x9
bic	x7, x8, x0
ldur	x12, [sp, #0x50]
eor	x7, x7, x12
eor	x3, x3, x7
str	x7, [sp, #0x160]
bic	x7, x20, x10
ldur	x20, [sp, #0x38]
eor	x11, x7, x20
eor	x8, x3, x11
str	x11, [sp, #0x158]
bic	x2, x2, x15
ldur	x7, [sp, #0x28]
eor	x3, x2, x7
eor	x11, x8, x3
eor	x2, x28, x11
eor	x8, x2, x22
ror	x8, x8, #0x24
mov	w8, w8
ldr	x28, [sp, #0x180]
bic	x22, x28, x8
str	x8, [sp, #0x150]
ror	x8, x27, #0x3f
mov	w27, w8
bic	x5, x24, x5
eor	x24, x5, x25
bic	x4, x13, x4
ldur	x28, [sp, #0x60]
eor	x8, x4, x28
eor	x4, x24, x8
bic	x0, x0, x12
eor	x13, x0, x26
eor	x0, x4, x13
bic	x4, x10, x20
eor	x5, x4, x23
eor	x0, x0, x5
bic	x4, x15, x7
eor	x6, x4, x6
eor	x4, x0, x6
eor	x20, x27, x4
eor	x0, x20, x3
lsr	x10, x0, #3
eor	x12, x22, x10
lsl	w0, w11, #1
ldur	x11, [sp, #0x18]
eor	x0, x0, x11
eor	x3, x0, x6
ror	x3, x3, #0x3e
mov	w11, w3
ldur	x25, [sp, #0x8]
eor	x3, x2, x25
lsr	x6, x3, #9
str	x6, [sp, #0x140]
eor	x3, x20, x19
lsr	x3, x3, #2
bic	x6, x6, x3
str	x3, [sp, #0x138]
eor	x6, x11, x6
eor	x3, x12, x6
str	x6, [sp, #0x130]
str	x12, [sp, #0x148]
eor	x6, x0, x8
ubfx	x23, x6, #20, #32
str	x23, [sp, #0x128]
lsl	w4, w4, #1
eor	x22, x4, x1
ldur	x1, [sp, #0x70]
eor	x25, x22, x1
bic	x1, x23, x25
eor	x4, x14, x21
ror	x4, x4, #0x32
mov	w8, w4
eor	x4, x1, x8
eor	x1, x3, x4
eor	x3, x20, x9
lsl	w26, w3, #6
stp	x26, x4, [sp, #0x118]
eor	x3, x0, x24
ror	x3, x3, #0x3f
mov	w4, w3
bic	x3, x26, x4
mov	x26, x4
ldur	x24, [sp, #0x20]
eor	x4, x22, x24
lsl	w21, w4, #18
eor	x3, x3, x21
eor	x1, x1, x3
str	x3, [sp, #0x110]
ldur	x3, [sp, #0x58]
eor	x3, x22, x3
lsr	x6, x3, #28
ldr	x4, [sp, #0x178]
eor	x3, x14, x4
ror	x3, x3, #0x25
mov	w28, w3
bic	x3, x6, x28
ldr	x27, [sp, #0x188]
eor	x4, x2, x27
lsr	x27, x4, #8
eor	x3, x3, x27
eor	x1, x1, x3
lsl	w19, w1, #1
stp	x1, x3, [sp, #0x100]
ldur	x1, [sp, #0x10]
eor	x1, x2, x1
lsl	w12, w1, #21
bic	x1, x8, x12
ldr	x3, [sp, #0x160]
eor	x3, x20, x3
lsr	x7, x3, #21
eor	x9, x1, x7
stur	x9, [sp, #0xf8]
eor	x1, x0, x5
ubfx	x1, x1, #19, #32
bic	x3, x10, x1
ldur	x4, [sp, #0x40]
eor	x4, x22, x4
lsl	w24, w4, #3
eor	x15, x3, x24
eor	x3, x9, x15
ldr	x4, [sp, #0x168]
stp	x15, x9, [sp, #0xf0]
eor	x4, x14, x4
ror	x4, x4, #0x38
mov	w15, w4
bic	x4, x21, x15
ldr	x5, [sp, #0x190]
eor	x2, x2, x5
lsl	w9, w2, #25
eor	x5, x4, x9
eor	x2, x3, x5
ldr	x4, [sp, #0x158]
eor	x3, x20, x4
lsl	w20, w3, #15
bic	x3, x27, x20
eor	x0, x0, x13
ror	x0, x0, #0x36
mov	w0, w0
eor	x23, x3, x0
eor	x2, x2, x23
ldur	x3, [sp, #0x30]
stur	x23, [sp, #0xe8]
eor	x3, x22, x3
lsr	x4, x3, #23
bic	x3, x11, x4
ldr	x13, [sp, #0x170]
eor	x13, x14, x13
ubfx	x14, x13, #25, #32
eor	x13, x3, x14
eor	x3, x2, x13
stur	x13, [sp, #0xe0]
eor	x13, x19, x3
stur	x13, [sp, #0xd8]
bic	x2, x28, x27
eor	x19, x13, x2
lsl	w13, w19, #21
eor	x2, x2, x20
ldr	x19, [sp, #0x150]
bic	x10, x19, x10
eor	x23, x10, x1
eor	x2, x2, x23
stp	x23, x13, [sp, #0xc8]
bic	x23, x25, x8
eor	x8, x23, x12
stur	x23, [sp, #0xc0]
eor	x2, x2, x8
mov	x13, x26
bic	x8, x13, x21
eor	x27, x8, x15
eor	x8, x2, x27
ldr	x2, [sp, #0x138]
bic	x10, x2, x11
eor	x10, x10, x4
eor	x22, x8, x10
stur	x10, [sp, #0xb8]
ror	x8, x22, #0x3f
mov	w26, w8
bic	x10, x12, x7
ldr	x8, [sp, #0x128]
eor	x23, x10, x8
stur	x23, [sp, #0xb0]
bic	x10, x1, x24
ldr	x1, [sp, #0x180]
eor	x10, x10, x1
eor	x12, x23, x10
bic	x15, x15, x9
ldr	x11, [sp, #0x118]
eor	x21, x15, x11
eor	x12, x12, x21
bic	x15, x20, x0
eor	x20, x15, x6
eor	x12, x12, x20
bic	x4, x4, x14
ldr	x15, [sp, #0x140]
eor	x4, x4, x15
eor	x23, x12, x4
stur	x4, [sp, #0xa8]
eor	x12, x26, x23
eor	x4, x12, x5
lsr	x4, x4, #21
ldur	x26, [sp, #0xd0]
bic	x5, x26, x4
stur	x4, [sp, #0xa0]
lsl	w3, w3, #1
bic	x4, x7, x8
eor	x4, x25, x4
mov	x7, #0x808b
eor	x4, x4, x7
bic	x1, x24, x1
eor	x1, x1, x19
eor	x8, x4, x1
bic	x7, x9, x11
eor	x7, x7, x13
eor	x8, x8, x7
bic	x0, x0, x6
eor	x0, x0, x28
eor	x6, x8, x0
bic	x8, x14, x15
eor	x15, x8, x2
eor	x8, x6, x15
eor	x11, x3, x8
eor	x2, x11, x10
ubfx	x6, x2, #20, #32
eor	x2, x5, x6
eor	x3, x11, x20
ubfx	x25, x3, #19, #32
lsl	w3, w23, #1
ldr	x19, [sp, #0x100]
eor	x26, x3, x19
eor	x3, x26, x7
lsl	w24, w3, #3
bic	x3, x25, x24
stp	x24, x25, [sp, #0x88]
ror	x5, x8, #0x3f
mov	w5, w5
eor	x14, x5, x22
ldr	x5, [sp, #0x148]
eor	x5, x14, x5
ror	x5, x5, #0x2c
mov	w24, w5
eor	x5, x3, x24
eor	x3, x2, x5
stur	x2, [sp, #0x98]
stp	x5, x24, [sp, #0x78]
ldr	x2, [sp, #0x108]
eor	x2, x14, x2
ror	x2, x2, #0x38
mov	w9, w2
ldur	x28, [sp, #0xd8]
eor	x2, x28, x27
lsl	w5, w2, #25
bic	x2, x9, x5
stur	x5, [sp, #0x70]
ldur	x5, [sp, #0xf0]
eor	x5, x12, x5
lsl	w25, w5, #6
eor	x19, x2, x25
eor	x2, x3, x19
ldur	x23, [sp, #0xe8]
stp	x19, x25, [sp, #0x60]
eor	x3, x12, x23
lsl	w7, w3, #15
eor	x3, x11, x21
ror	x3, x3, #0x36
mov	w5, w3
bic	x3, x7, x5
eor	x1, x26, x1
lsr	x1, x1, #28
eor	x3, x3, x1
eor	x2, x2, x3
stp	x3, x5, [sp, #0x50]
eor	x0, x26, x0
lsr	x19, x0, #23
ldr	x8, [sp, #0x110]
eor	x0, x14, x8
ubfx	x3, x0, #25, #32
bic	x0, x19, x3
ldur	x23, [sp, #0xc8]
eor	x5, x28, x23
lsr	x10, x5, #9
eor	x13, x0, x10
eor	x21, x2, x13
stur	x13, [sp, #0x48]
lsl	w20, w21, #1
ldur	x23, [sp, #0xc0]
eor	x0, x28, x23
ror	x0, x0, #0x24
mov	w22, w0
bic	x0, x24, x22
ldur	x2, [sp, #0xe0]
eor	x2, x12, x2
lsr	x2, x2, #3
eor	x13, x0, x2
ldur	x0, [sp, #0xa8]
stur	x13, [sp, #0x8]
eor	x0, x11, x0
ror	x0, x0, #0x3e
mov	w0, w0
ldur	x5, [sp, #0xf8]
eor	x5, x12, x5
lsr	x8, x5, #2
bic	x5, x10, x8
eor	x12, x0, x5
eor	x5, x13, x12
str	x12, [sp, #0x190]
eor	x27, x26, x4
bic	x4, x6, x27
ldr	x12, [sp, #0x130]
eor	x12, x14, x12
ror	x12, x12, #0x32
mov	w12, w12
eor	x4, x4, x12
eor	x5, x5, x4
ldur	x23, [sp, #0xb0]
str	x4, [sp, #0x188]
eor	x4, x11, x23
ror	x4, x4, #0x3f
mov	w4, w4
bic	x13, x25, x4
eor	x11, x26, x15
lsl	w11, w11, #18
eor	x13, x13, x11
eor	x5, x5, x13
str	x13, [sp, #0x180]
ldr	x13, [sp, #0x120]
eor	x13, x14, x13
ror	x13, x13, #0x25
mov	w23, w13
bic	x13, x1, x23
ldur	x14, [sp, #0xb8]
eor	x14, x28, x14
lsr	x25, x14, #8
eor	x14, x13, x25
eor	x13, x5, x14
str	x14, [sp, #0x178]
eor	x5, x20, x13
ldur	x28, [sp, #0xa0]
str	x5, [sp, #0x170]
bic	x5, x28, x6
eor	x5, x27, x5
mov	w6, #0x1
movk	w6, #0x8000, lsl #16
str	x6, [sp, #0x168]
eor	x24, x5, x6
ldr	x5, [sp, #0x170]
eor	x6, x5, x24
str	x6, [sp, #0x160]
bic	x14, x23, x25
eor	x6, x14, x7
str	x14, [sp, #0x158]
bic	x14, x22, x2
ldur	x5, [sp, #0x90]
eor	x15, x14, x5
eor	x6, x6, x15
str	x15, [sp, #0x150]
bic	x14, x27, x12
ldur	x27, [sp, #0xd0]
eor	x15, x14, x27
eor	x6, x6, x15
bic	x15, x4, x11
eor	x26, x15, x9
eor	x6, x6, x26
bic	x15, x8, x0
eor	x20, x15, x19
eor	x15, x6, x20
str	x20, [sp, #0x148]
ror	x6, x15, #0x3f
mov	w6, w6
eor	x6, x6, x21
bic	x11, x11, x9
ldur	x9, [sp, #0x70]
eor	x21, x11, x9
eor	x11, x6, x21
lsr	x11, x11, #21
str	x11, [sp, #0x140]
bic	x11, x12, x27
eor	x11, x11, x28
bic	x2, x2, x5
ldur	x27, [sp, #0x88]
eor	x2, x2, x27
eor	x5, x11, x2
eor	x5, x5, x21
bic	x7, x25, x7
ldur	x21, [sp, #0x58]
eor	x7, x7, x21
eor	x5, x5, x7
bic	x0, x0, x19
eor	x19, x0, x3
eor	x12, x5, x19
lsl	w5, w12, #1
ldur	x0, [sp, #0x80]
bic	x0, x27, x0
eor	x0, x0, x22
eor	x22, x24, x0
ldur	x20, [sp, #0x68]
bic	x9, x9, x20
eor	x4, x9, x4
eor	x9, x22, x4
bic	x1, x21, x1
eor	x27, x1, x23
eor	x1, x9, x27
bic	x3, x3, x10
eor	x9, x3, x8
eor	x8, x1, x9
eor	x3, x5, x8
ldur	x1, [sp, #0x78]
eor	x1, x3, x1
ubfx	x1, x1, #20, #32
ldr	x23, [sp, #0x140]
bic	x5, x23, x1
ldr	x21, [sp, #0x160]
str	x1, [sp, #0x138]
eor	x1, x21, x5
mov	x5, #-0x7fffffff80000000
movk	x5, #0x8081
eor	x1, x1, x5
ldr	x20, [sp, #0x170]
str	x5, [sp, #0x130]
eor	x4, x20, x4
lsl	w25, w4, #3
stur	x25, [sp, #0x38]
ror	x4, x8, #0x3f
mov	w4, w4
eor	x23, x4, x15
ldur	x4, [sp, #0x8]
eor	x4, x23, x4
ror	x4, x4, #0x2c
mov	w5, w4
bic	x4, x25, x5
stur	x5, [sp, #0x30]
lsl	w5, w13, #1
eor	x21, x5, x12
eor	x5, x21, x14
ror	x5, x5, #0x24
mov	w22, w5
eor	x5, x4, x22
eor	x4, x1, x5
stur	x1, [sp, #0x40]
eor	x1, x21, x26
lsl	w28, w1, #25
stp	x28, x5, [sp, #0x20]
eor	x1, x6, x2
lsl	w5, w1, #6
bic	x1, x28, x5
mov	x28, x5
ldur	x15, [sp, #0x98]
eor	x2, x3, x15
ror	x2, x2, #0x3f
mov	w10, w2
eor	x2, x1, x10
eor	x1, x4, x2
ldur	x4, [sp, #0x60]
stur	x2, [sp, #0x18]
eor	x2, x3, x4
ror	x2, x2, #0x36
mov	w2, w2
eor	x0, x20, x0
lsr	x4, x0, #28
bic	x0, x2, x4
stp	x4, x2, [sp, #0x8]
ldr	x4, [sp, #0x188]
eor	x2, x23, x4
ror	x2, x2, #0x25
mov	w26, w2
eor	x2, x0, x26
eor	x0, x1, x2
ldr	x12, [sp, #0x180]
str	x2, [sp, #0x128]
eor	x1, x23, x12
ubfx	x2, x1, #25, #32
ldr	x15, [sp, #0x150]
str	x2, [sp, #0x120]
eor	x1, x21, x15
lsr	x8, x1, #9
bic	x1, x2, x8
eor	x2, x6, x11
lsr	x11, x2, #2
eor	x14, x1, x11
eor	x24, x0, x14
ror	x0, x24, #0x3f
stp	x24, x14, [sp, #0x110]
mov	w25, w0
ldr	x24, [sp, #0x148]
eor	x0, x21, x24
lsr	x15, x0, #8
bic	x1, x26, x15
eor	x0, x6, x7
lsl	w7, w0, #15
eor	x0, x1, x7
str	x1, [sp, #0x108]
eor	x1, x6, x19
lsr	x6, x1, #3
bic	x1, x22, x6
ldur	x4, [sp, #0x50]
eor	x2, x3, x4
ubfx	x13, x2, #19, #32
eor	x5, x1, x13
eor	x2, x0, x5
ldr	x12, [sp, #0x190]
str	x5, [sp, #0x100]
eor	x0, x23, x12
ror	x0, x0, #0x32
mov	w24, w0
ldr	x1, [sp, #0x160]
bic	x0, x1, x24
ldr	x14, [sp, #0x158]
eor	x4, x21, x14
lsl	w14, w4, #21
eor	x4, x0, x14
eor	x2, x2, x4
eor	x4, x20, x9
lsl	w9, w4, #18
bic	x4, x10, x9
ldr	x12, [sp, #0x178]
eor	x5, x23, x12
ror	x5, x5, #0x38
mov	w23, w5
eor	x4, x4, x23
eor	x2, x2, x4
stur	x4, [sp, #0xf8]
ldur	x4, [sp, #0x48]
eor	x3, x3, x4
ror	x3, x3, #0x3e
mov	w12, w3
bic	x3, x11, x12
eor	x4, x20, x27
lsr	x21, x4, #23
eor	x4, x3, x21
eor	x3, x2, x4
stur	x4, [sp, #0xf0]
eor	x19, x25, x3
ldur	x2, [sp, #0x30]
bic	x4, x2, x22
eor	x2, x4, x6
eor	x4, x19, x2
ror	x4, x4, #0x2c
mov	w4, w4
stur	x4, [sp, #0xe8]
bic	x4, x8, x11
eor	x22, x12, x4
eor	x2, x2, x22
ldr	x27, [sp, #0x138]
bic	x1, x27, x1
eor	x4, x1, x24
eor	x1, x2, x4
mov	x11, x28
stur	x4, [sp, #0xe0]
bic	x2, x11, x10
eor	x2, x2, x9
eor	x1, x1, x2
ldur	x4, [sp, #0x8]
stur	x2, [sp, #0xd8]
bic	x2, x4, x26
eor	x2, x2, x15
eor	x26, x1, x2
stur	x2, [sp, #0xd0]
lsl	w2, w26, #1
bic	x1, x24, x14
ldr	x5, [sp, #0x140]
eor	x1, x1, x5
bic	x6, x6, x13
ldur	x28, [sp, #0x38]
eor	x20, x6, x28
eor	x6, x1, x20
bic	x9, x9, x23
ldur	x24, [sp, #0x20]
eor	x25, x9, x24
eor	x6, x6, x25
bic	x9, x15, x7
ldur	x15, [sp, #0x10]
eor	x9, x9, x15
eor	x6, x6, x9
stp	x9, x25, [sp, #0xc0]
bic	x10, x12, x21
ldr	x9, [sp, #0x120]
eor	x12, x10, x9
eor	x6, x6, x12
eor	x10, x2, x6
eor	x0, x10, x0
ror	x0, x0, #0x24
mov	w0, w0
ldur	x25, [sp, #0xe8]
bic	x2, x25, x0
stur	x0, [sp, #0xb8]
ror	x0, x3, #0x3f
mov	w25, w0
bic	x0, x14, x5
eor	x14, x0, x27
bic	x0, x13, x28
ldur	x3, [sp, #0x30]
eor	x0, x0, x3
eor	x3, x14, x0
bic	x5, x23, x24
eor	x5, x5, x11
eor	x3, x3, x5
bic	x7, x7, x15
eor	x23, x7, x4
eor	x3, x3, x23
bic	x4, x21, x9
eor	x4, x4, x8
eor	x3, x3, x4
eor	x13, x25, x3
eor	x7, x13, x12
lsr	x28, x7, #3
eor	x2, x2, x28
stur	x2, [sp, #0xb0]
lsl	w2, w6, #1
ldr	x24, [sp, #0x110]
eor	x15, x2, x24
eor	x2, x15, x4
ror	x2, x2, #0x3e
mov	w27, w2
ldr	x2, [sp, #0x100]
eor	x2, x10, x2
lsr	x24, x2, #9
eor	x1, x13, x1
lsr	x1, x1, #2
bic	x2, x24, x1
stp	x1, x24, [sp, #0xa0]
eor	x12, x27, x2
ldur	x2, [sp, #0xb0]
eor	x1, x2, x12
stur	x12, [sp, #0x98]
eor	x0, x15, x0
ubfx	x12, x0, #20, #32
lsl	w0, w3, #1
eor	x4, x0, x26
ldur	x9, [sp, #0x40]
eor	x2, x4, x9
bic	x0, x12, x2
stp	x2, x12, [sp, #0x88]
eor	x2, x19, x22
ror	x2, x2, #0x32
mov	w12, w2
eor	x7, x0, x12
eor	x0, x1, x7
eor	x1, x13, x20
lsl	w26, w1, #6
stp	x26, x7, [sp, #0x78]
eor	x1, x15, x14
ror	x1, x1, #0x3f
mov	w8, w1
bic	x1, x26, x8
mov	x26, x8
ldr	x14, [sp, #0x118]
eor	x2, x4, x14
lsl	w14, w2, #18
eor	x6, x1, x14
eor	x0, x0, x6
ldur	x7, [sp, #0x28]
stur	x6, [sp, #0x70]
eor	x1, x4, x7
lsr	x8, x1, #28
ldur	x2, [sp, #0xe0]
eor	x1, x19, x2
ror	x1, x1, #0x25
mov	w7, w1
bic	x1, x8, x7
ldur	x3, [sp, #0xf0]
eor	x2, x10, x3
lsr	x6, x2, #8
eor	x1, x1, x6
eor	x21, x0, x1
lsl	w0, w21, #1
ldr	x11, [sp, #0x108]
stp	x21, x1, [sp, #0x60]
eor	x1, x10, x11
lsl	w11, w1, #21
bic	x1, x12, x11
ldur	x25, [sp, #0xc8]
eor	x2, x13, x25
lsr	x9, x2, #21
eor	x3, x1, x9
stur	x3, [sp, #0x58]
eor	x1, x15, x23
ubfx	x24, x1, #19, #32
bic	x1, x28, x24
ldur	x2, [sp, #0x18]
eor	x2, x4, x2
lsl	w22, w2, #3
eor	x2, x1, x22
eor	x1, x3, x2
stur	x2, [sp, #0x50]
ldur	x2, [sp, #0xd0]
eor	x2, x19, x2
ror	x2, x2, #0x38
mov	w3, w2
bic	x2, x14, x3
ldur	x20, [sp, #0xf8]
eor	x10, x10, x20
lsl	w20, w10, #25
eor	x21, x2, x20
eor	x2, x1, x21
ldur	x1, [sp, #0xc0]
eor	x1, x13, x1
lsl	w1, w1, #15
bic	x10, x6, x1
eor	x5, x15, x5
ror	x5, x5, #0x36
mov	w13, w5
eor	x10, x10, x13
eor	x5, x2, x10
ldr	x15, [sp, #0x128]
stur	x10, [sp, #0x48]
eor	x2, x4, x15
lsr	x2, x2, #23
bic	x10, x27, x2
ldur	x4, [sp, #0xd8]
eor	x4, x19, x4
ubfx	x4, x4, #25, #32
eor	x10, x10, x4
eor	x15, x5, x10
eor	x5, x0, x15
stp	x5, x10, [sp, #0x38]
bic	x0, x7, x6
eor	x6, x5, x0
lsl	w5, w6, #21
stur	x5, [sp, #0x30]
eor	x0, x0, x1
ldur	x25, [sp, #0xb8]
bic	x5, x25, x28
eor	x6, x5, x24
eor	x5, x0, x6
ldur	x0, [sp, #0x88]
stur	x6, [sp, #0x28]
bic	x6, x0, x12
eor	x10, x6, x11
stur	x6, [sp, #0x20]
eor	x5, x5, x10
mov	x19, x26
bic	x6, x19, x14
eor	x10, x6, x3
eor	x5, x5, x10
ldur	x14, [sp, #0xa0]
bic	x6, x14, x27
eor	x6, x6, x2
eor	x23, x5, x6
stur	x6, [sp, #0x18]
ror	x5, x23, #0x3f
mov	w26, w5
bic	x6, x11, x9
ldur	x5, [sp, #0x90]
eor	x27, x6, x5
stur	x27, [sp, #0x10]
bic	x11, x24, x22
ldur	x6, [sp, #0xe8]
eor	x24, x11, x6
eor	x27, x27, x24
bic	x3, x3, x20
ldur	x12, [sp, #0x78]
eor	x11, x3, x12
eor	x3, x27, x11
bic	x1, x1, x13
eor	x1, x1, x8
eor	x3, x3, x1
bic	x2, x2, x4
ldur	x27, [sp, #0xa8]
eor	x28, x2, x27
eor	x2, x3, x28
stur	x28, [sp, #0x8]
eor	x28, x26, x2
eor	x3, x28, x21
lsr	x21, x3, #21
ldur	x26, [sp, #0x30]
bic	x3, x26, x21
str	x21, [sp, #0x128]
lsl	w26, w15, #1
bic	x5, x9, x5
eor	x0, x0, x5
mov	x5, #0x8009
movk	x5, #0x8000, lsl #48
eor	x15, x0, x5
bic	x0, x22, x6
eor	x21, x0, x25
eor	x0, x15, x21
bic	x5, x20, x12
eor	x5, x5, x19
eor	x6, x0, x5
bic	x0, x13, x8
eor	x0, x0, x7
eor	x6, x6, x0
bic	x4, x4, x27
eor	x14, x4, x14
eor	x4, x6, x14
eor	x22, x26, x4
eor	x6, x22, x24
ubfx	x9, x6, #20, #32
eor	x13, x3, x9
str	x13, [sp, #0x120]
eor	x1, x22, x1
ubfx	x24, x1, #19, #32
lsl	w1, w2, #1
ldur	x2, [sp, #0x60]
eor	x25, x1, x2
eor	x1, x25, x5
lsl	w12, w1, #3
bic	x1, x24, x12
stp	x12, x24, [sp, #0x110]
ror	x2, x4, #0x3f
mov	w2, w2
eor	x20, x2, x23
ldur	x2, [sp, #0xb0]
eor	x2, x20, x2
ror	x2, x2, #0x2c
mov	w26, w2
eor	x8, x1, x26
eor	x1, x13, x8
ldur	x4, [sp, #0x68]
stp	x8, x26, [sp, #0x100]
eor	x2, x20, x4
ror	x2, x2, #0x38
mov	w13, w2
ldur	x2, [sp, #0x38]
eor	x3, x2, x10
lsl	w4, w3, #25
bic	x3, x13, x4
stur	x4, [sp, #0xf8]
ldur	x4, [sp, #0x50]
eor	x4, x28, x4
lsl	w19, w4, #6
eor	x4, x3, x19
eor	x3, x1, x4
ldur	x1, [sp, #0x48]
stp	x4, x19, [sp, #0xe8]
eor	x1, x28, x1
lsl	w8, w1, #15
eor	x1, x22, x11
ror	x1, x1, #0x36
mov	w1, w1
bic	x4, x8, x1
stur	x1, [sp, #0xe0]
eor	x1, x25, x21
lsr	x1, x1, #28
eor	x12, x4, x1
eor	x3, x3, x12
stur	x12, [sp, #0xd8]
eor	x0, x25, x0
lsr	x10, x0, #23
ldur	x0, [sp, #0x70]
eor	x0, x20, x0
ubfx	x7, x0, #25, #32
bic	x0, x10, x7
ldur	x5, [sp, #0x28]
eor	x4, x2, x5
lsr	x11, x4, #9
eor	x0, x0, x11
eor	x4, x3, x0
stur	x0, [sp, #0xd0]
lsl	w24, w4, #1
ldur	x6, [sp, #0x20]
eor	x0, x2, x6
ror	x0, x0, #0x24
mov	w6, w0
bic	x0, x26, x6
ldur	x3, [sp, #0x40]
eor	x3, x28, x3
lsr	x3, x3, #3
eor	x23, x0, x3
ldur	x26, [sp, #0x8]
stur	x23, [sp, #0xc8]
eor	x0, x22, x26
ror	x0, x0, #0x3e
mov	w12, w0
ldur	x0, [sp, #0x58]
eor	x0, x28, x0
lsr	x21, x0, #2
bic	x0, x11, x21
eor	x0, x12, x0
eor	x5, x23, x0
stur	x0, [sp, #0xc0]
eor	x26, x25, x15
bic	x15, x9, x26
ldur	x0, [sp, #0x98]
eor	x0, x20, x0
ror	x0, x0, #0x32
mov	w0, w0
eor	x28, x15, x0
eor	x5, x5, x28
ldur	x15, [sp, #0x10]
stur	x28, [sp, #0xb8]
eor	x15, x22, x15
ror	x15, x15, #0x3f
mov	w28, w15
bic	x15, x19, x28
eor	x14, x25, x14
lsl	w22, w14, #18
eor	x23, x15, x22
eor	x5, x5, x23
ldur	x14, [sp, #0x80]
stur	x23, [sp, #0xb0]
eor	x14, x20, x14
ror	x14, x14, #0x25
mov	w23, w14
bic	x14, x1, x23
ldur	x25, [sp, #0x18]
eor	x2, x2, x25
lsr	x19, x2, #8
eor	x25, x14, x19
eor	x27, x5, x25
eor	x20, x24, x27
stp	x20, x25, [sp, #0xa0]
ldr	x2, [sp, #0x128]
bic	x5, x2, x9
eor	x5, x26, x5
mov	x9, #0x8a
eor	x24, x5, x9
eor	x20, x20, x24
bic	x14, x23, x19
eor	x9, x14, x8
stp	x14, x20, [sp, #0x90]
bic	x14, x6, x3
ldr	x5, [sp, #0x118]
eor	x14, x14, x5
eor	x9, x9, x14
stur	x14, [sp, #0x88]
bic	x20, x26, x0
ldur	x26, [sp, #0x30]
eor	x14, x20, x26
eor	x9, x9, x14
bic	x14, x28, x22
eor	x25, x14, x13
eor	x9, x9, x25
bic	x14, x21, x12
eor	x15, x14, x10
eor	x14, x9, x15
stur	x15, [sp, #0x80]
ror	x9, x14, #0x3f
mov	w9, w9
eor	x9, x9, x4
bic	x4, x22, x13
ldur	x22, [sp, #0xf8]
eor	x4, x4, x22
eor	x13, x9, x4
lsr	x15, x13, #21
stur	x15, [sp, #0x78]
bic	x0, x0, x26
eor	x13, x0, x2
bic	x0, x3, x5
ldr	x3, [sp, #0x110]
eor	x0, x0, x3
eor	x2, x13, x0
eor	x2, x2, x4
bic	x4, x19, x8
ldur	x8, [sp, #0xe0]
eor	x19, x4, x8
eor	x2, x2, x19
bic	x4, x12, x10
eor	x10, x4, x7
eor	x4, x2, x10
lsl	w2, w4, #1
ldr	x26, [sp, #0x108]
bic	x3, x3, x26
eor	x3, x3, x6
eor	x6, x24, x3
ldur	x5, [sp, #0xf0]
bic	x5, x22, x5
eor	x5, x5, x28
eor	x6, x6, x5
bic	x1, x8, x1
eor	x8, x1, x23
eor	x1, x6, x8
stur	x8, [sp, #0x70]
bic	x6, x7, x11
eor	x6, x6, x21
eor	x1, x1, x6
eor	x7, x2, x1
ldr	x8, [sp, #0x100]
eor	x2, x7, x8
ubfx	x2, x2, #20, #32
bic	x8, x15, x2
stur	x2, [sp, #0x68]
ldur	x2, [sp, #0x98]
eor	x8, x2, x8
ldr	x2, [sp, #0x198]
eor	x2, x8, x2
ldur	x15, [sp, #0xa0]
eor	x5, x15, x5
lsl	w24, w5, #3
stur	x24, [sp, #0x58]
ror	x1, x1, #0x3f
mov	w1, w1
eor	x21, x1, x14
ldur	x28, [sp, #0xc8]
eor	x1, x21, x28
ror	x1, x1, #0x2c
mov	w26, w1
bic	x8, x24, x26
lsl	w1, w27, #1
eor	x1, x1, x4
eor	x4, x1, x20
ror	x4, x4, #0x24
mov	w5, w4
eor	x8, x8, x5
eor	x4, x2, x8
stp	x8, x26, [sp, #0x48]
stur	x2, [sp, #0x60]
eor	x2, x1, x25
lsl	w27, w2, #25
eor	x0, x9, x0
lsl	w2, w0, #6
bic	x0, x27, x2
stp	x2, x27, [sp, #0x38]
ldr	x2, [sp, #0x120]
eor	x2, x7, x2
ror	x2, x2, #0x3f
mov	w11, w2
eor	x8, x0, x11
eor	x0, x4, x8
ldur	x14, [sp, #0xe8]
eor	x2, x7, x14
ror	x2, x2, #0x36
mov	w28, w2
stp	x28, x8, [sp, #0x28]
eor	x2, x15, x3
lsr	x4, x2, #28
bic	x2, x28, x4
ldur	x28, [sp, #0xb8]
eor	x3, x21, x28
ror	x3, x3, #0x25
mov	w25, w3
eor	x2, x2, x25
eor	x0, x0, x2
ldur	x23, [sp, #0xb0]
stur	x2, [sp, #0x20]
eor	x2, x21, x23
ubfx	x3, x2, #25, #32
ldur	x2, [sp, #0x88]
stur	x3, [sp, #0x18]
eor	x2, x1, x2
lsr	x28, x2, #9
bic	x2, x3, x28
eor	x3, x9, x13
lsr	x20, x3, #2
eor	x12, x2, x20
eor	x23, x0, x12
ror	x0, x23, #0x3f
stp	x23, x12, [sp, #0x8]
mov	w26, w0
ldur	x22, [sp, #0x80]
eor	x0, x1, x22
lsr	x22, x0, #8
bic	x2, x25, x22
eor	x0, x9, x19
lsl	w14, w0, #15
eor	x0, x2, x14
str	x2, [sp, #0x128]
eor	x2, x9, x10
lsr	x9, x2, #3
bic	x2, x5, x9
ldur	x3, [sp, #0xd8]
eor	x3, x7, x3
ubfx	x13, x3, #19, #32
eor	x27, x2, x13
eor	x0, x0, x27
ldur	x10, [sp, #0xc0]
str	x27, [sp, #0x120]
eor	x2, x21, x10
ror	x2, x2, #0x32
mov	w23, w2
ldur	x8, [sp, #0x98]
bic	x3, x8, x23
ldur	x12, [sp, #0x90]
eor	x1, x1, x12
lsl	w12, w1, #21
eor	x1, x3, x12
eor	x0, x0, x1
eor	x1, x15, x6
lsl	w24, w1, #18
bic	x1, x11, x24
ldur	x2, [sp, #0xa8]
eor	x2, x21, x2
ror	x2, x2, #0x38
mov	w6, w2
eor	x21, x1, x6
eor	x0, x0, x21
ldur	x1, [sp, #0xd0]
str	x21, [sp, #0x118]
eor	x1, x7, x1
ror	x1, x1, #0x3e
mov	w27, w1
bic	x1, x20, x27
ldur	x2, [sp, #0x70]
eor	x2, x15, x2
lsr	x21, x2, #23
eor	x7, x1, x21
eor	x10, x0, x7
eor	x19, x26, x10
ldur	x0, [sp, #0x50]
bic	x1, x0, x5
eor	x0, x1, x9
eor	x1, x19, x0
ror	x1, x1, #0x2c
mov	w1, w1
stp	x1, x7, [sp, #0x108]
bic	x1, x28, x20
eor	x5, x27, x1
eor	x0, x0, x5
ldur	x15, [sp, #0x68]
bic	x1, x15, x8
eor	x2, x1, x23
eor	x0, x0, x2
ldur	x20, [sp, #0x38]
bic	x1, x20, x11
eor	x1, x1, x24
eor	x0, x0, x1
mov	x8, x4
stp	x1, x2, [sp, #0xf8]
bic	x1, x8, x25
eor	x2, x1, x22
eor	x1, x0, x2
stur	x2, [sp, #0xf0]
lsl	w11, w1, #1
bic	x2, x23, x12
ldur	x0, [sp, #0x78]
eor	x7, x2, x0
bic	x2, x9, x13
ldur	x9, [sp, #0x58]
eor	x25, x2, x9
eor	x2, x7, x25
bic	x4, x24, x6
ldur	x24, [sp, #0x40]
eor	x23, x4, x24
eor	x4, x2, x23
bic	x22, x22, x14
ldur	x2, [sp, #0x28]
eor	x22, x22, x2
eor	x4, x4, x22
stp	x22, x23, [sp, #0xe0]
bic	x22, x27, x21
ldur	x26, [sp, #0x18]
eor	x23, x22, x26
eor	x22, x4, x23
eor	x11, x11, x22
eor	x3, x11, x3
ror	x3, x3, #0x24
mov	w3, w3
ldr	x4, [sp, #0x108]
bic	x27, x4, x3
stur	x3, [sp, #0xd8]
ror	x3, x10, #0x3f
mov	w4, w3
bic	x0, x12, x0
eor	x3, x0, x15
bic	x0, x13, x9
ldur	x9, [sp, #0x50]
eor	x10, x0, x9
eor	x0, x3, x10
bic	x6, x6, x24
eor	x6, x6, x20
eor	x0, x0, x6
bic	x2, x14, x2
eor	x13, x2, x8
eor	x0, x0, x13
bic	x2, x21, x26
eor	x8, x2, x28
eor	x2, x0, x8
eor	x0, x4, x2
eor	x4, x0, x23
lsr	x14, x4, #3
eor	x15, x27, x14
lsl	w4, w22, #1
ldur	x23, [sp, #0x8]
eor	x21, x4, x23
eor	x4, x21, x8
ror	x4, x4, #0x3e
mov	w20, w4
ldr	x27, [sp, #0x120]
eor	x4, x11, x27
lsr	x24, x4, #9
eor	x4, x0, x7
lsr	x9, x4, #2
bic	x4, x24, x9
stp	x9, x24, [sp, #0xc0]
eor	x7, x20, x4
eor	x4, x15, x7
stur	x7, [sp, #0xb8]
stur	x15, [sp, #0xd0]
eor	x7, x21, x10
ubfx	x7, x7, #20, #32
stur	x7, [sp, #0xb0]
lsl	w2, w2, #1
eor	x22, x2, x1
ldur	x1, [sp, #0x60]
eor	x27, x22, x1
bic	x1, x7, x27
eor	x2, x19, x5
ror	x2, x2, #0x32
mov	w26, w2
eor	x2, x1, x26
eor	x1, x4, x2
stur	x2, [sp, #0xa8]
eor	x2, x0, x25
lsl	w28, w2, #6
eor	x2, x21, x3
ror	x2, x2, #0x3f
mov	w3, w2
bic	x2, x28, x3
ldur	x12, [sp, #0x10]
stur	x3, [sp, #0xa0]
eor	x3, x22, x12
lsl	w12, w3, #18
eor	x15, x2, x12
eor	x1, x1, x15
ldur	x5, [sp, #0x48]
eor	x2, x22, x5
lsr	x5, x2, #28
ldr	x2, [sp, #0x100]
stp	x5, x15, [sp, #0x90]
eor	x2, x19, x2
ror	x2, x2, #0x25
mov	w3, w2
bic	x2, x5, x3
ldr	x7, [sp, #0x110]
stur	x3, [sp, #0x88]
eor	x3, x11, x7
lsr	x7, x3, #8
eor	x2, x2, x7
eor	x9, x1, x2
lsl	w24, w9, #1
ldr	x5, [sp, #0x128]
stp	x9, x2, [sp, #0x78]
eor	x1, x11, x5
lsl	w3, w1, #21
bic	x1, x26, x3
ldur	x4, [sp, #0xe8]
eor	x2, x0, x4
lsr	x8, x2, #21
eor	x23, x1, x8
stur	x23, [sp, #0x70]
eor	x1, x21, x13
ubfx	x15, x1, #19, #32
bic	x1, x14, x15
ldur	x5, [sp, #0x30]
eor	x2, x22, x5
lsl	w25, w2, #3
eor	x9, x1, x25
eor	x1, x23, x9
ldur	x23, [sp, #0xf0]
stur	x9, [sp, #0x68]
eor	x2, x19, x23
ror	x2, x2, #0x38
mov	w23, w2
bic	x2, x12, x23
ldr	x4, [sp, #0x118]
eor	x4, x11, x4
lsl	w10, w4, #25
eor	x13, x2, x10
eor	x1, x1, x13
ldur	x2, [sp, #0xe0]
eor	x0, x0, x2
lsl	w11, w0, #15
bic	x2, x7, x11
eor	x0, x21, x6
ror	x0, x0, #0x36
mov	w0, w0
eor	x9, x2, x0
eor	x1, x1, x9
stur	x9, [sp, #0x60]
ldur	x9, [sp, #0x20]
eor	x2, x22, x9
lsr	x6, x2, #23
bic	x2, x20, x6
ldur	x4, [sp, #0xf8]
eor	x4, x19, x4
ubfx	x22, x4, #25, #32
eor	x2, x2, x22
eor	x21, x1, x2
eor	x4, x24, x21
ldur	x24, [sp, #0x88]
stp	x4, x2, [sp, #0x50]
bic	x1, x24, x7
eor	x2, x4, x1
lsl	w9, w2, #21
eor	x1, x1, x11
ldur	x24, [sp, #0xd8]
bic	x2, x24, x14
eor	x4, x2, x15
eor	x1, x1, x4
stur	x4, [sp, #0x40]
bic	x4, x27, x26
eor	x2, x4, x3
stur	x4, [sp, #0x38]
eor	x1, x1, x2
ldur	x19, [sp, #0xa0]
bic	x2, x19, x12
eor	x7, x2, x23
eor	x1, x1, x7
ldur	x12, [sp, #0xc0]
bic	x2, x12, x20
eor	x2, x2, x6
eor	x14, x1, x2
stur	x2, [sp, #0x30]
ror	x1, x14, #0x3f
mov	w26, w1
bic	x2, x3, x8
ldur	x1, [sp, #0xb0]
eor	x4, x2, x1
stur	x4, [sp, #0x28]
bic	x3, x15, x25
ldr	x2, [sp, #0x108]
eor	x20, x3, x2
eor	x4, x4, x20
bic	x3, x23, x10
eor	x3, x3, x28
eor	x4, x4, x3
bic	x5, x11, x0
ldur	x11, [sp, #0x90]
eor	x23, x5, x11
eor	x15, x4, x23
bic	x5, x6, x22
ldur	x4, [sp, #0xc8]
eor	x5, x5, x4
eor	x6, x15, x5
stur	x5, [sp, #0x20]
eor	x15, x26, x6
eor	x5, x15, x13
lsr	x13, x5, #21
bic	x26, x9, x13
stur	x13, [sp, #0x18]
stur	x9, [sp, #0x48]
lsl	w9, w21, #1
bic	x1, x8, x1
eor	x1, x27, x1
mov	w8, #0x8009
movk	w8, #0x8000, lsl #16
eor	x21, x1, x8
bic	x1, x25, x2
eor	x13, x1, x24
eor	x2, x21, x13
bic	x1, x10, x28
eor	x1, x1, x19
eor	x2, x2, x1
bic	x0, x0, x11
ldur	x24, [sp, #0x88]
eor	x5, x0, x24
eor	x0, x2, x5
bic	x2, x22, x4
eor	x24, x2, x12
eor	x0, x0, x24
eor	x27, x9, x0
eor	x2, x27, x20
ubfx	x12, x2, #20, #32
eor	x19, x26, x12
stur	x19, [sp, #0x10]
eor	x2, x27, x23
ubfx	x25, x2, #19, #32
lsl	w2, w6, #1
ldur	x9, [sp, #0x78]
eor	x10, x2, x9
eor	x1, x10, x1
lsl	w2, w1, #3
bic	x1, x25, x2
stur	x25, [sp, #0x8]
str	x2, [sp, #0x128]
ror	x0, x0, #0x3f
mov	w0, w0
eor	x0, x0, x14
ldur	x8, [sp, #0xd0]
eor	x2, x0, x8
ror	x2, x2, #0x2c
mov	w4, w2
eor	x2, x1, x4
eor	x1, x19, x2
stp	x2, x4, [sp, #0x118]
ldur	x2, [sp, #0x80]
eor	x2, x0, x2
ror	x2, x2, #0x38
mov	w14, w2
ldur	x19, [sp, #0x50]
eor	x2, x19, x7
lsl	w28, w2, #25
bic	x2, x14, x28
ldur	x9, [sp, #0x68]
str	x28, [sp, #0x110]
eor	x4, x15, x9
lsl	w28, w4, #6
eor	x7, x2, x28
eor	x2, x1, x7
ldur	x9, [sp, #0x60]
stp	x7, x28, [sp, #0x100]
eor	x1, x15, x9
lsl	w8, w1, #15
eor	x1, x27, x3
ror	x1, x1, #0x36
mov	w1, w1
bic	x3, x8, x1
stur	x1, [sp, #0xf8]
eor	x1, x10, x13
lsr	x1, x1, #28
eor	x3, x3, x1
eor	x2, x2, x3
stur	x3, [sp, #0xf0]
eor	x3, x10, x5
lsr	x7, x3, #23
ldur	x3, [sp, #0x98]
eor	x3, x0, x3
ubfx	x5, x3, #25, #32
bic	x3, x7, x5
ldur	x4, [sp, #0x40]
eor	x4, x19, x4
lsr	x9, x4, #9
eor	x4, x3, x9
eor	x3, x2, x4
stur	x4, [sp, #0xe8]
lsl	w23, w3, #1
ldur	x4, [sp, #0x38]
eor	x2, x19, x4
ror	x2, x2, #0x24
mov	w6, w2
ldr	x4, [sp, #0x120]
bic	x2, x4, x6
ldur	x13, [sp, #0x58]
eor	x4, x15, x13
lsr	x22, x4, #3
eor	x4, x2, x22
stur	x4, [sp, #0xe0]
ldur	x2, [sp, #0x20]
eor	x2, x27, x2
ror	x2, x2, #0x3e
mov	w20, w2
ldur	x2, [sp, #0x70]
eor	x2, x15, x2
lsr	x11, x2, #2
bic	x2, x9, x11
eor	x13, x20, x2
eor	x2, x4, x13
stur	x13, [sp, #0xd8]
eor	x4, x10, x21
bic	x13, x12, x4
ldur	x15, [sp, #0xb8]
eor	x15, x0, x15
ror	x15, x15, #0x32
mov	w21, w15
eor	x13, x13, x21
eor	x2, x2, x13
stur	x13, [sp, #0xd0]
ldur	x13, [sp, #0x28]
eor	x13, x27, x13
ror	x13, x13, #0x3f
mov	w27, w13
bic	x13, x28, x27
eor	x10, x10, x24
lsl	w28, w10, #18
eor	x13, x13, x28
eor	x2, x2, x13
ldur	x10, [sp, #0xa8]
stur	x13, [sp, #0xc8]
eor	x0, x0, x10
ror	x0, x0, #0x25
mov	w13, w0
bic	x0, x1, x13
ldur	x10, [sp, #0x30]
eor	x10, x19, x10
lsr	x25, x10, #8
eor	x19, x0, x25
eor	x26, x2, x19
stur	x19, [sp, #0xc0]
eor	x0, x23, x26
ldur	x19, [sp, #0x18]
stur	x0, [sp, #0xb8]
bic	x0, x19, x12
eor	x0, x4, x0
mov	w2, #0xa
movk	w2, #0x8000, lsl #16
eor	x23, x0, x2
ldur	x0, [sp, #0xb8]
eor	x2, x0, x23
bic	x12, x13, x25
eor	x0, x12, x8
stp	x12, x2, [sp, #0xa8]
bic	x10, x6, x22
ldur	x2, [sp, #0x8]
eor	x10, x10, x2
eor	x0, x0, x10
stur	x10, [sp, #0xa0]
bic	x24, x4, x21
ldur	x4, [sp, #0x48]
eor	x10, x24, x4
eor	x10, x0, x10
bic	x0, x27, x28
eor	x0, x0, x14
eor	x10, x10, x0
bic	x12, x11, x20
eor	x15, x12, x7
eor	x12, x10, x15
stur	x15, [sp, #0x98]
ror	x10, x12, #0x3f
mov	w10, w10
eor	x10, x10, x3
bic	x3, x28, x14
ldr	x28, [sp, #0x110]
eor	x14, x3, x28
eor	x3, x10, x14
lsr	x3, x3, #21
stur	x3, [sp, #0x90]
bic	x3, x21, x4
eor	x19, x3, x19
bic	x2, x22, x2
ldr	x22, [sp, #0x128]
eor	x3, x2, x22
eor	x2, x19, x3
eor	x2, x2, x14
bic	x4, x25, x8
ldur	x21, [sp, #0xf8]
eor	x8, x4, x21
eor	x2, x2, x8
bic	x4, x20, x7
eor	x14, x4, x5
eor	x4, x2, x14
lsl	w2, w4, #1
ldr	x15, [sp, #0x120]
bic	x7, x22, x15
eor	x20, x7, x6
eor	x7, x23, x20
ldr	x15, [sp, #0x108]
bic	x6, x28, x15
eor	x6, x6, x27
eor	x7, x7, x6
bic	x1, x21, x1
eor	x1, x1, x13
eor	x7, x7, x1
bic	x5, x5, x9
eor	x5, x5, x11
eor	x9, x7, x5
eor	x7, x2, x9
ldr	x2, [sp, #0x118]
eor	x2, x7, x2
ubfx	x2, x2, #20, #32
ldur	x11, [sp, #0x90]
bic	x13, x11, x2
stur	x2, [sp, #0x88]
ldur	x11, [sp, #0xb0]
eor	x2, x11, x13
mov	w11, #0x808b
movk	w11, #0x8000, lsl #16
eor	x2, x2, x11
ldur	x15, [sp, #0xb8]
eor	x6, x15, x6
lsl	w23, w6, #3
stur	x23, [sp, #0x78]
ror	x6, x9, #0x3f
mov	w6, w6
eor	x6, x6, x12
ldur	x22, [sp, #0xe0]
eor	x9, x6, x22
ror	x9, x9, #0x2c
mov	w25, w9
bic	x9, x23, x25
lsl	w11, w26, #1
eor	x12, x11, x4
eor	x4, x12, x24
ror	x4, x4, #0x24
mov	w11, w4
eor	x9, x9, x11
eor	x4, x2, x9
stp	x9, x25, [sp, #0x68]
stur	x2, [sp, #0x80]
eor	x0, x12, x0
lsl	w26, w0, #25
eor	x0, x10, x3
lsl	w2, w0, #6
bic	x0, x26, x2
ldur	x9, [sp, #0x10]
stp	x2, x26, [sp, #0x58]
eor	x2, x7, x9
ror	x2, x2, #0x3f
mov	w3, w2
eor	x2, x0, x3
eor	x0, x4, x2
stur	x2, [sp, #0x50]
ldr	x2, [sp, #0x100]
eor	x2, x7, x2
ror	x2, x2, #0x36
mov	w4, w2
stur	x4, [sp, #0x48]
eor	x2, x15, x20
lsr	x27, x2, #28
bic	x2, x4, x27
ldur	x20, [sp, #0xd0]
eor	x4, x6, x20
ror	x4, x4, #0x25
mov	w24, w4
eor	x9, x2, x24
eor	x2, x0, x9
ldur	x13, [sp, #0xc8]
eor	x0, x6, x13
ubfx	x4, x0, #25, #32
ldur	x23, [sp, #0xa0]
stp	x4, x9, [sp, #0x38]
eor	x0, x12, x23
lsr	x28, x0, #9
bic	x4, x4, x28
eor	x0, x10, x19
lsr	x0, x0, #2
eor	x4, x4, x0
eor	x22, x2, x4
ror	x2, x22, #0x3f
stp	x22, x4, [sp, #0x28]
mov	w19, w2
ldur	x21, [sp, #0x98]
eor	x2, x12, x21
lsr	x13, x2, #8
bic	x4, x24, x13
stur	x4, [sp, #0x20]
eor	x2, x10, x8
lsl	w9, w2, #15
eor	x2, x4, x9
eor	x4, x10, x14
lsr	x14, x4, #3
bic	x4, x11, x14
ldur	x8, [sp, #0xf0]
eor	x8, x7, x8
ubfx	x8, x8, #19, #32
eor	x25, x4, x8
eor	x2, x2, x25
ldur	x4, [sp, #0xd8]
stur	x25, [sp, #0x18]
eor	x4, x6, x4
ror	x4, x4, #0x32
mov	w22, w4
ldur	x4, [sp, #0xb0]
bic	x20, x4, x22
ldur	x10, [sp, #0xa8]
eor	x10, x12, x10
lsl	w21, w10, #21
eor	x10, x20, x21
eor	x2, x2, x10
eor	x5, x15, x5
lsl	w23, w5, #18
bic	x5, x3, x23
ldur	x10, [sp, #0xc0]
eor	x6, x6, x10
ror	x6, x6, #0x38
mov	w6, w6
eor	x5, x5, x6
eor	x2, x2, x5
ldur	x10, [sp, #0xe8]
stur	x5, [sp, #0x10]
eor	x5, x7, x10
ror	x5, x5, #0x3e
mov	w25, w5
bic	x5, x0, x25
eor	x1, x15, x1
lsr	x1, x1, #23
eor	x5, x5, x1
eor	x10, x2, x5
stur	x5, [sp, #0x8]
eor	x15, x19, x10
ldur	x2, [sp, #0x70]
bic	x5, x2, x11
eor	x2, x5, x14
eor	x5, x15, x2
ror	x5, x5, #0x2c
mov	w12, w5
str	x12, [sp, #0x128]
bic	x0, x28, x0
eor	x19, x25, x0
eor	x0, x2, x19
ldur	x26, [sp, #0x88]
bic	x2, x26, x4
eor	x4, x2, x22
eor	x0, x0, x4
ldur	x5, [sp, #0x58]
bic	x2, x5, x3
eor	x2, x2, x23
eor	x0, x0, x2
stp	x2, x4, [sp, #0x118]
bic	x2, x27, x24
eor	x2, x2, x13
eor	x0, x0, x2
str	x2, [sp, #0x110]
lsl	w11, w0, #1
bic	x3, x22, x21
ldur	x2, [sp, #0x90]
eor	x3, x3, x2
bic	x7, x14, x8
ldur	x4, [sp, #0x78]
eor	x12, x7, x4
eor	x24, x3, x12
bic	x7, x23, x6
ldur	x22, [sp, #0x60]
eor	x14, x7, x22
eor	x23, x24, x14
bic	x7, x13, x9
ldur	x13, [sp, #0x48]
eor	x24, x7, x13
eor	x23, x23, x24
stp	x24, x14, [sp, #0x100]
bic	x7, x25, x1
ldur	x25, [sp, #0x38]
eor	x24, x7, x25
eor	x23, x23, x24
eor	x11, x11, x23
eor	x7, x11, x20
ror	x7, x7, #0x24
mov	w14, w7
ldr	x7, [sp, #0x128]
bic	x20, x7, x14
stur	x14, [sp, #0xf8]
ror	x7, x10, #0x3f
mov	w10, w7
bic	x2, x21, x2
eor	x21, x2, x26
bic	x2, x8, x4
ldur	x4, [sp, #0x70]
eor	x4, x2, x4
eor	x2, x21, x4
bic	x6, x6, x22
eor	x8, x6, x5
eor	x2, x2, x8
bic	x5, x9, x13
eor	x13, x5, x27
eor	x5, x2, x13
bic	x1, x1, x25
eor	x2, x1, x28
eor	x1, x5, x2
eor	x9, x10, x1
eor	x5, x9, x24
lsr	x6, x5, #3
eor	x25, x20, x6
lsl	w5, w23, #1
ldur	x22, [sp, #0x28]
eor	x24, x5, x22
eor	x2, x24, x2
ror	x2, x2, #0x3e
mov	w23, w2
ldur	x2, [sp, #0x18]
eor	x2, x11, x2
lsr	x22, x2, #9
eor	x2, x9, x3
lsr	x2, x2, #2
bic	x3, x22, x2
stp	x2, x22, [sp, #0xe0]
eor	x3, x23, x3
eor	x2, x25, x3
stur	x3, [sp, #0xd8]
stur	x25, [sp, #0xf0]
eor	x3, x24, x4
ubfx	x3, x3, #20, #32
stur	x3, [sp, #0xd0]
lsl	w1, w1, #1
eor	x25, x1, x0
ldur	x0, [sp, #0x80]
eor	x26, x25, x0
bic	x0, x3, x26
eor	x1, x15, x19
ror	x1, x1, #0x32
mov	w10, w1
eor	x14, x0, x10
eor	x0, x2, x14
eor	x1, x9, x12
lsl	w27, w1, #6
eor	x1, x24, x21
ror	x1, x1, #0x3f
mov	w28, w1
bic	x1, x27, x28
ldur	x12, [sp, #0x30]
stp	x28, x14, [sp, #0xc0]
eor	x2, x25, x12
lsl	w19, w2, #18
eor	x1, x1, x19
eor	x0, x0, x1
ldur	x5, [sp, #0x68]
stur	x1, [sp, #0xb8]
eor	x1, x25, x5
lsr	x28, x1, #28
ldr	x4, [sp, #0x120]
eor	x1, x15, x4
ror	x1, x1, #0x25
mov	w5, w1
bic	x1, x28, x5
ldur	x22, [sp, #0x8]
eor	x2, x11, x22
lsr	x20, x2, #8
eor	x1, x1, x20
eor	x0, x0, x1
lsl	w7, w0, #1
ldur	x12, [sp, #0x20]
stp	x0, x1, [sp, #0xa8]
eor	x0, x11, x12
lsl	w21, w0, #21
bic	x1, x10, x21
ldr	x0, [sp, #0x108]
eor	x0, x9, x0
lsr	x0, x0, #21
eor	x3, x1, x0
stur	x3, [sp, #0xa0]
eor	x1, x24, x13
ubfx	x14, x1, #19, #32
bic	x1, x6, x14
ldur	x2, [sp, #0x50]
eor	x2, x25, x2
lsl	w12, w2, #3
eor	x2, x1, x12
eor	x1, x3, x2
ldr	x22, [sp, #0x110]
stur	x2, [sp, #0x98]
eor	x2, x15, x22
ror	x2, x2, #0x38
mov	w3, w2
bic	x2, x19, x3
ldur	x4, [sp, #0x10]
eor	x4, x11, x4
lsl	w11, w4, #25
eor	x13, x2, x11
eor	x1, x1, x13
ldr	x2, [sp, #0x100]
eor	x2, x9, x2
lsl	w22, w2, #15
bic	x2, x20, x22
eor	x4, x24, x8
ror	x4, x4, #0x36
mov	w8, w4
eor	x4, x2, x8
eor	x2, x1, x4
ldur	x9, [sp, #0x40]
stur	x4, [sp, #0x90]
eor	x1, x25, x9
lsr	x1, x1, #23
bic	x4, x23, x1
ldr	x9, [sp, #0x118]
eor	x9, x15, x9
ubfx	x9, x9, #25, #32
eor	x4, x4, x9
eor	x24, x2, x4
eor	x7, x7, x24
stp	x7, x4, [sp, #0x80]
bic	x2, x5, x20
eor	x4, x7, x2
lsl	w4, w4, #21
stur	x4, [sp, #0x78]
eor	x2, x2, x22
ldur	x20, [sp, #0xf8]
bic	x4, x20, x6
eor	x4, x4, x14
eor	x2, x2, x4
stur	x4, [sp, #0x70]
bic	x6, x26, x10
eor	x4, x6, x21
stur	x6, [sp, #0x68]
eor	x2, x2, x4
ldur	x15, [sp, #0xc0]
bic	x4, x15, x19
eor	x7, x4, x3
eor	x2, x2, x7
ldur	x25, [sp, #0xe0]
bic	x4, x25, x23
eor	x4, x4, x1
eor	x19, x2, x4
ror	x2, x19, #0x3f
mov	w6, w2
bic	x2, x21, x0
ldur	x23, [sp, #0xd0]
eor	x10, x2, x23
stp	x10, x4, [sp, #0x58]
bic	x4, x14, x12
ldr	x2, [sp, #0x128]
eor	x21, x4, x2
eor	x4, x10, x21
bic	x3, x3, x11
mov	x14, x27
eor	x3, x3, x14
eor	x4, x4, x3
bic	x10, x22, x8
eor	x22, x10, x28
eor	x10, x4, x22
bic	x1, x1, x9
ldur	x4, [sp, #0xe8]
eor	x27, x1, x4
eor	x1, x10, x27
stur	x27, [sp, #0x50]
eor	x10, x6, x1
eor	x6, x10, x13
lsr	x13, x6, #21
ldur	x27, [sp, #0x78]
bic	x6, x27, x13
stur	x13, [sp, #0x48]
lsl	w24, w24, #1
bic	x0, x0, x23
eor	x0, x26, x0
mov	x13, #0x8b
movk	x13, #0x8000, lsl #48
eor	x23, x0, x13
bic	x0, x12, x2
eor	x13, x0, x20
eor	x0, x23, x13
bic	x2, x11, x14
eor	x2, x2, x15
eor	x0, x0, x2
bic	x8, x8, x28
eor	x5, x8, x5
eor	x0, x0, x5
bic	x4, x9, x4
eor	x28, x4, x25
eor	x4, x0, x28
eor	x0, x24, x4
eor	x8, x0, x21
ubfx	x12, x8, #20, #32
eor	x11, x6, x12
stur	x11, [sp, #0x40]
eor	x6, x0, x22
ubfx	x27, x6, #19, #32
lsl	w1, w1, #1
ldur	x20, [sp, #0xa8]
eor	x21, x1, x20
eor	x1, x21, x2
lsl	w2, w1, #3
bic	x1, x27, x2
stp	x2, x27, [sp, #0x30]
ror	x2, x4, #0x3f
mov	w2, w2
eor	x19, x2, x19
ldur	x25, [sp, #0xf0]
eor	x2, x19, x25
ror	x2, x2, #0x2c
mov	w4, w2
eor	x14, x1, x4
eor	x1, x11, x14
ldur	x20, [sp, #0xb0]
stp	x14, x4, [sp, #0x20]
eor	x2, x19, x20
ror	x2, x2, #0x38
mov	w11, w2
ldur	x15, [sp, #0x80]
eor	x2, x15, x7
lsl	w25, w2, #25
bic	x2, x11, x25
ldur	x20, [sp, #0x98]
stur	x25, [sp, #0x18]
eor	x4, x10, x20
lsl	w25, w4, #6
eor	x14, x2, x25
eor	x2, x1, x14
ldur	x4, [sp, #0x90]
stp	x14, x25, [sp, #0x8]
eor	x1, x10, x4
lsl	w9, w1, #15
eor	x1, x0, x3
ror	x1, x1, #0x36
mov	w1, w1
bic	x3, x9, x1
str	x1, [sp, #0x128]
eor	x1, x21, x13
lsr	x1, x1, #28
eor	x3, x3, x1
eor	x2, x2, x3
str	x3, [sp, #0x120]
eor	x3, x21, x5
lsr	x20, x3, #23
ldur	x8, [sp, #0xb8]
eor	x3, x19, x8
ubfx	x5, x3, #25, #32
bic	x3, x20, x5
ldur	x4, [sp, #0x70]
eor	x4, x15, x4
lsr	x8, x4, #9
eor	x4, x3, x8
eor	x3, x2, x4
str	x4, [sp, #0x118]
lsl	w26, w3, #1
ldur	x6, [sp, #0x68]
eor	x2, x15, x6
ror	x2, x2, #0x24
mov	w7, w2
ldur	x4, [sp, #0x28]
bic	x2, x4, x7
ldur	x4, [sp, #0x88]
eor	x4, x10, x4
lsr	x22, x4, #3
eor	x13, x2, x22
ldur	x27, [sp, #0x50]
str	x13, [sp, #0x110]
eor	x2, x0, x27
ror	x2, x2, #0x3e
mov	w24, w2
ldur	x14, [sp, #0xa0]
eor	x2, x10, x14
lsr	x6, x2, #2
bic	x2, x8, x6
eor	x4, x24, x2
eor	x2, x13, x4
str	x4, [sp, #0x108]
eor	x10, x21, x23
bic	x4, x12, x10
ldur	x13, [sp, #0xd8]
eor	x13, x19, x13
ror	x13, x13, #0x32
mov	w13, w13
eor	x4, x4, x13
eor	x2, x2, x4
str	x4, [sp, #0x100]
ldur	x4, [sp, #0x58]
eor	x0, x0, x4
ror	x0, x0, #0x3f
mov	w23, w0
bic	x0, x25, x23
eor	x4, x21, x28
lsl	w21, w4, #18
eor	x4, x0, x21
eor	x0, x2, x4
ldur	x2, [sp, #0xc8]
stur	x4, [sp, #0xf8]
eor	x2, x19, x2
ror	x2, x2, #0x25
mov	w19, w2
bic	x2, x1, x19
ldur	x4, [sp, #0x60]
eor	x4, x15, x4
lsr	x27, x4, #8
eor	x2, x2, x27
eor	x0, x0, x2
stur	x2, [sp, #0xf0]
eor	x2, x26, x0
ldur	x4, [sp, #0x48]
stur	x2, [sp, #0xe8]
bic	x2, x4, x12
eor	x2, x10, x2
mov	x12, #0x8089
movk	x12, #0x8000, lsl #48
eor	x26, x2, x12
ldur	x2, [sp, #0xe8]
eor	x12, x2, x26
stur	x12, [sp, #0xe0]
bic	x12, x19, x27
eor	x2, x12, x9
stur	x12, [sp, #0xd8]
bic	x12, x7, x22
ldur	x25, [sp, #0x38]
eor	x14, x12, x25
eor	x2, x2, x14
stur	x14, [sp, #0xd0]
bic	x28, x10, x13
ldur	x15, [sp, #0x78]
eor	x10, x28, x15
eor	x2, x2, x10
bic	x10, x23, x21
eor	x12, x10, x11
eor	x2, x2, x12
bic	x10, x6, x24
eor	x10, x10, x20
eor	x14, x2, x10
stur	x10, [sp, #0xc8]
ror	x2, x14, #0x3f
mov	w2, w2
eor	x10, x2, x3
bic	x3, x21, x11
ldur	x2, [sp, #0x18]
eor	x11, x3, x2
eor	x3, x10, x11
lsr	x21, x3, #21
stur	x21, [sp, #0xc0]
bic	x3, x13, x15
eor	x21, x3, x4
bic	x3, x22, x25
ldur	x4, [sp, #0x30]
eor	x3, x3, x4
eor	x13, x21, x3
eor	x11, x13, x11
bic	x9, x27, x9
ldr	x22, [sp, #0x128]
eor	x9, x9, x22
eor	x13, x11, x9
bic	x11, x24, x20
eor	x11, x11, x5
eor	x13, x13, x11
lsl	w15, w13, #1
ldur	x20, [sp, #0x28]
bic	x4, x4, x20
eor	x24, x4, x7
eor	x7, x26, x24
ldur	x4, [sp, #0x10]
bic	x2, x2, x4
eor	x4, x2, x23
eor	x2, x7, x4
bic	x1, x22, x1
eor	x1, x1, x19
eor	x2, x2, x1
bic	x5, x5, x8
eor	x8, x5, x6
eor	x5, x2, x8
eor	x7, x15, x5
ldur	x15, [sp, #0x20]
eor	x2, x7, x15
ubfx	x22, x2, #20, #32
ldur	x20, [sp, #0xc0]
bic	x2, x20, x22
ldur	x19, [sp, #0xe0]
stur	x22, [sp, #0xb8]
eor	x2, x19, x2
mov	x6, #0x8003
movk	x6, #0x8000, lsl #48
eor	x2, x2, x6
ldur	x15, [sp, #0xe8]
eor	x4, x15, x4
lsl	w23, w4, #3
stur	x23, [sp, #0xa8]
ror	x4, x5, #0x3f
mov	w4, w4
eor	x20, x4, x14
ldr	x22, [sp, #0x110]
eor	x4, x20, x22
ror	x4, x4, #0x2c
mov	w14, w4
bic	x4, x23, x14
lsl	w0, w0, #1
eor	x19, x0, x13
eor	x0, x19, x28
ror	x0, x0, #0x24
mov	w6, w0
eor	x5, x4, x6
eor	x0, x2, x5
stp	x5, x14, [sp, #0x98]
stur	x2, [sp, #0xb0]
eor	x2, x19, x12
lsl	w26, w2, #25
eor	x2, x10, x3
lsl	w4, w2, #6
bic	x2, x26, x4
ldur	x3, [sp, #0x40]
stp	x4, x26, [sp, #0x88]
eor	x3, x7, x3
ror	x3, x3, #0x3f
mov	w3, w3
eor	x2, x2, x3
eor	x0, x0, x2
ldur	x14, [sp, #0x8]
stur	x2, [sp, #0x80]
eor	x2, x7, x14
ror	x2, x2, #0x36
mov	w4, w2
stur	x4, [sp, #0x78]
eor	x2, x15, x24
lsr	x27, x2, #28
bic	x2, x4, x27
ldr	x24, [sp, #0x100]
eor	x4, x20, x24
ror	x4, x4, #0x25
mov	w24, w4
eor	x2, x2, x24
eor	x0, x0, x2
ldur	x23, [sp, #0xf8]
stur	x2, [sp, #0x70]
eor	x2, x20, x23
ubfx	x4, x2, #25, #32
ldur	x14, [sp, #0xd0]
stur	x4, [sp, #0x68]
eor	x2, x19, x14
lsr	x28, x2, #9
bic	x2, x4, x28
eor	x4, x10, x21
lsr	x22, x4, #2
eor	x2, x2, x22
eor	x12, x0, x2
ror	x0, x12, #0x3f
stp	x12, x2, [sp, #0x58]
mov	w14, w0
ldur	x26, [sp, #0xc8]
eor	x0, x19, x26
lsr	x21, x0, #8
bic	x2, x24, x21
eor	x0, x10, x9
lsl	w5, w0, #15
eor	x0, x2, x5
stur	x2, [sp, #0x50]
eor	x2, x10, x11
lsr	x9, x2, #3
bic	x2, x6, x9
ldr	x10, [sp, #0x120]
eor	x4, x7, x10
ubfx	x13, x4, #19, #32
eor	x25, x2, x13
eor	x2, x0, x25
ldr	x10, [sp, #0x108]
stur	x25, [sp, #0x8]
eor	x0, x20, x10
ror	x0, x0, #0x32
mov	w10, w0
ldur	x11, [sp, #0xe0]
bic	x0, x11, x10
ldur	x12, [sp, #0xd8]
eor	x4, x19, x12
lsl	w12, w4, #21
eor	x4, x0, x12
eor	x2, x2, x4
eor	x4, x15, x8
lsl	w23, w4, #18
bic	x4, x3, x23
ldur	x8, [sp, #0xf0]
eor	x8, x20, x8
ror	x8, x8, #0x38
mov	w8, w8
eor	x4, x4, x8
eor	x2, x2, x4
str	x4, [sp, #0x128]
ldr	x4, [sp, #0x118]
eor	x4, x7, x4
ror	x4, x4, #0x3e
mov	w25, w4
bic	x4, x22, x25
eor	x1, x15, x1
lsr	x19, x1, #23
eor	x1, x4, x19
eor	x7, x2, x1
str	x1, [sp, #0x120]
eor	x15, x14, x7
ldur	x1, [sp, #0xa0]
bic	x2, x1, x6
eor	x1, x2, x9
eor	x2, x15, x1
ror	x2, x2, #0x2c
mov	w20, w2
str	x20, [sp, #0x118]
bic	x2, x28, x22
eor	x20, x25, x2
eor	x1, x1, x20
ldur	x6, [sp, #0xb8]
bic	x2, x6, x11
eor	x4, x2, x10
eor	x1, x1, x4
ldur	x11, [sp, #0x88]
bic	x2, x11, x3
eor	x2, x2, x23
eor	x1, x1, x2
stp	x2, x4, [sp, #0x40]
bic	x2, x27, x24
eor	x22, x2, x21
eor	x3, x1, x22
stur	x22, [sp, #0x38]
lsl	w14, w3, #1
bic	x1, x10, x12
ldur	x4, [sp, #0xc0]
eor	x22, x1, x4
bic	x1, x9, x13
ldur	x26, [sp, #0xa8]
eor	x1, x1, x26
eor	x2, x22, x1
bic	x9, x23, x8
ldur	x24, [sp, #0x90]
eor	x10, x9, x24
eor	x9, x2, x10
stur	x10, [sp, #0x30]
bic	x10, x21, x5
ldur	x2, [sp, #0x78]
eor	x23, x10, x2
eor	x9, x9, x23
stur	x23, [sp, #0x28]
bic	x10, x25, x19
ldur	x25, [sp, #0x68]
eor	x23, x10, x25
eor	x21, x9, x23
eor	x9, x14, x21
eor	x0, x9, x0
ror	x0, x0, #0x24
mov	w14, w0
ldr	x10, [sp, #0x118]
bic	x0, x10, x14
stur	x14, [sp, #0x20]
ror	x7, x7, #0x3f
mov	w14, w7
bic	x4, x12, x4
eor	x7, x4, x6
bic	x4, x13, x26
ldur	x6, [sp, #0xa0]
eor	x12, x4, x6
eor	x4, x7, x12
bic	x6, x8, x24
eor	x8, x6, x11
eor	x4, x4, x8
bic	x2, x5, x2
eor	x13, x2, x27
eor	x2, x4, x13
bic	x4, x19, x25
eor	x4, x4, x28
eor	x2, x2, x4
eor	x24, x14, x2
eor	x5, x24, x23
lsr	x6, x5, #3
eor	x14, x0, x6
stur	x14, [sp, #0x18]
lsl	w0, w21, #1
ldur	x5, [sp, #0x58]
eor	x0, x0, x5
eor	x4, x0, x4
ror	x4, x4, #0x3e
mov	w19, w4
ldur	x25, [sp, #0x8]
eor	x4, x9, x25
lsr	x23, x4, #9
eor	x4, x24, x22
lsr	x4, x4, #2
bic	x5, x23, x4
stp	x4, x23, [sp, #0x8]
eor	x5, x19, x5
eor	x4, x14, x5
str	x5, [sp, #0x110]
eor	x5, x0, x12
ubfx	x5, x5, #20, #32
lsl	w2, w2, #1
eor	x21, x2, x3
ldur	x2, [sp, #0xb0]
eor	x26, x21, x2
bic	x2, x5, x26
stp	x26, x5, [sp, #0xd8]
eor	x3, x15, x20
ror	x3, x3, #0x32
mov	w12, w3
eor	x3, x2, x12
eor	x2, x4, x3
eor	x1, x24, x1
lsl	w27, w1, #6
stp	x27, x3, [sp, #0xc8]
eor	x1, x0, x7
ror	x1, x1, #0x3f
mov	w28, w1
bic	x1, x27, x28
mov	x27, x28
ldur	x22, [sp, #0x60]
eor	x3, x21, x22
lsl	w25, w3, #18
eor	x20, x1, x25
eor	x1, x2, x20
ldur	x5, [sp, #0x98]
stur	x20, [sp, #0xc0]
eor	x2, x21, x5
lsr	x28, x2, #28
ldur	x4, [sp, #0x48]
eor	x2, x15, x4
ror	x2, x2, #0x25
mov	w5, w2
bic	x2, x28, x5
ldr	x22, [sp, #0x120]
eor	x3, x9, x22
lsr	x3, x3, #8
eor	x2, x2, x3
eor	x22, x1, x2
lsl	w7, w22, #1
ldur	x20, [sp, #0x50]
stp	x22, x2, [sp, #0xb0]
eor	x1, x9, x20
lsl	w11, w1, #21
bic	x1, x12, x11
ldur	x2, [sp, #0x30]
eor	x2, x24, x2
lsr	x14, x2, #21
eor	x4, x1, x14
stur	x4, [sp, #0xa8]
eor	x1, x0, x13
ubfx	x10, x1, #19, #32
bic	x1, x6, x10
ldur	x2, [sp, #0x80]
eor	x2, x21, x2
lsl	w20, w2, #3
eor	x22, x1, x20
eor	x1, x4, x22
stur	x22, [sp, #0xa0]
ldur	x22, [sp, #0x38]
eor	x2, x15, x22
ror	x2, x2, #0x38
mov	w22, w2
bic	x2, x25, x22
ldr	x4, [sp, #0x128]
eor	x4, x9, x4
lsl	w9, w4, #25
eor	x13, x2, x9
eor	x1, x1, x13
ldur	x23, [sp, #0x28]
eor	x2, x24, x23
lsl	w23, w2, #15
bic	x2, x3, x23
eor	x0, x0, x8
ror	x0, x0, #0x36
mov	w0, w0
eor	x4, x2, x0
eor	x1, x1, x4
ldur	x2, [sp, #0x70]
stur	x4, [sp, #0x98]
eor	x2, x21, x2
lsr	x4, x2, #23
bic	x2, x19, x4
ldur	x8, [sp, #0x40]
eor	x8, x15, x8
ubfx	x8, x8, #25, #32
eor	x24, x2, x8
eor	x1, x1, x24
eor	x7, x7, x1
stp	x7, x24, [sp, #0x88]
bic	x2, x5, x3
eor	x7, x7, x2
lsl	w3, w7, #21
stur	x3, [sp, #0x80]
eor	x2, x2, x23
ldur	x21, [sp, #0x20]
bic	x3, x21, x6
eor	x26, x3, x10
eor	x2, x2, x26
stur	x26, [sp, #0x78]
ldur	x26, [sp, #0xd8]
bic	x6, x26, x12
eor	x3, x6, x11
stur	x6, [sp, #0x70]
eor	x2, x2, x3
mov	x15, x27
bic	x3, x15, x25
eor	x7, x3, x22
eor	x2, x2, x7
ldur	x12, [sp, #0x8]
bic	x3, x12, x19
eor	x3, x3, x4
eor	x24, x2, x3
stur	x3, [sp, #0x68]
ror	x2, x24, #0x3f
mov	w27, w2
bic	x3, x11, x14
ldur	x2, [sp, #0xe0]
eor	x11, x3, x2
stur	x11, [sp, #0x60]
bic	x3, x10, x20
ldr	x6, [sp, #0x118]
eor	x25, x3, x6
eor	x3, x11, x25
bic	x10, x22, x9
ldur	x11, [sp, #0xc8]
eor	x19, x10, x11
eor	x3, x3, x19
bic	x10, x23, x0
eor	x22, x10, x28
eor	x10, x3, x22
bic	x4, x4, x8
ldur	x3, [sp, #0x10]
eor	x23, x4, x3
eor	x4, x10, x23
stur	x23, [sp, #0x58]
eor	x10, x27, x4
eor	x13, x10, x13
lsr	x13, x13, #21
ldur	x27, [sp, #0x80]
bic	x23, x27, x13
stur	x13, [sp, #0x50]
lsl	w1, w1, #1
bic	x2, x14, x2
eor	x2, x26, x2
mov	x13, #0x8002
movk	x13, #0x8000, lsl #48
eor	x14, x2, x13
bic	x2, x20, x6
eor	x13, x2, x21
eor	x6, x14, x13
bic	x2, x9, x11
eor	x2, x2, x15
eor	x6, x6, x2
bic	x0, x0, x28
eor	x5, x0, x5
eor	x0, x6, x5
bic	x3, x8, x3
eor	x27, x3, x12
eor	x0, x0, x27
eor	x20, x1, x0
eor	x1, x20, x25
ubfx	x12, x1, #20, #32
eor	x11, x23, x12
stur	x11, [sp, #0x48]
eor	x1, x20, x22
ubfx	x26, x1, #19, #32
lsl	w1, w4, #1
ldur	x22, [sp, #0xb0]
eor	x21, x1, x22
eor	x1, x21, x2
lsl	w23, w1, #3
bic	x1, x26, x23
stp	x23, x26, [sp, #0x30]
ror	x0, x0, #0x3f
mov	w0, w0
eor	x0, x0, x24
ldur	x2, [sp, #0x18]
eor	x2, x0, x2
ror	x2, x2, #0x2c
mov	w24, w2
eor	x2, x1, x24
eor	x1, x11, x2
stp	x2, x24, [sp, #0x20]
ldur	x11, [sp, #0xb8]
eor	x2, x0, x11
ror	x2, x2, #0x38
mov	w9, w2
ldur	x2, [sp, #0x88]
eor	x3, x2, x7
lsl	w25, w3, #25
bic	x3, x9, x25
ldur	x22, [sp, #0xa0]
stur	x25, [sp, #0x18]
eor	x4, x10, x22
lsl	w25, w4, #6
eor	x7, x3, x25
eor	x3, x1, x7
ldur	x4, [sp, #0x98]
stp	x7, x25, [sp, #0x8]
eor	x1, x10, x4
lsl	w8, w1, #15
eor	x1, x20, x19
ror	x1, x1, #0x36
mov	w1, w1
bic	x4, x8, x1
str	x1, [sp, #0x108]
eor	x1, x21, x13
lsr	x1, x1, #28
eor	x4, x4, x1
eor	x3, x3, x4
str	x4, [sp, #0x100]
eor	x4, x21, x5
lsr	x13, x4, #23
ldur	x4, [sp, #0xc0]
eor	x4, x0, x4
ubfx	x28, x4, #25, #32
bic	x4, x13, x28
ldur	x26, [sp, #0x78]
eor	x5, x2, x26
lsr	x5, x5, #9
eor	x4, x4, x5
eor	x19, x3, x4
stur	x4, [sp, #0xf8]
lsl	w23, w19, #1
ldur	x6, [sp, #0x70]
eor	x3, x2, x6
ror	x3, x3, #0x24
mov	w7, w3
bic	x4, x24, x7
ldur	x24, [sp, #0x90]
eor	x3, x10, x24
lsr	x3, x3, #3
eor	x22, x4, x3
ldur	x4, [sp, #0x58]
stur	x22, [sp, #0xf0]
eor	x4, x20, x4
ror	x4, x4, #0x3e
mov	w24, w4
ldur	x15, [sp, #0xa8]
eor	x4, x10, x15
lsr	x6, x4, #2
bic	x4, x5, x6
eor	x10, x24, x4
eor	x4, x22, x10
stur	x10, [sp, #0xe8]
eor	x10, x21, x14
bic	x14, x12, x10
ldr	x11, [sp, #0x110]
eor	x11, x0, x11
ror	x11, x11, #0x32
mov	w11, w11
eor	x22, x14, x11
eor	x4, x4, x22
ldur	x14, [sp, #0x60]
stur	x22, [sp, #0xc8]
eor	x14, x20, x14
ror	x14, x14, #0x3f
mov	w22, w14
bic	x14, x25, x22
eor	x15, x21, x27
lsl	w26, w15, #18
eor	x14, x14, x26
eor	x4, x4, x14
stur	x14, [sp, #0xc0]
ldur	x14, [sp, #0xd0]
eor	x0, x0, x14
ror	x0, x0, #0x25
mov	w21, w0
bic	x0, x1, x21
ldur	x14, [sp, #0x68]
eor	x2, x2, x14
lsr	x14, x2, #8
eor	x0, x0, x14
eor	x20, x4, x0
eor	x15, x23, x20
ldur	x4, [sp, #0x50]
stp	x15, x0, [sp, #0xb0]
bic	x0, x4, x12
eor	x0, x10, x0
mov	x2, #0x80
movk	x2, #0x8000, lsl #48
eor	x23, x0, x2
eor	x0, x15, x23
stp	x0, x15, [sp, #0xa8]
bic	x12, x21, x14
eor	x0, x12, x8
bic	x2, x7, x3
ldur	x25, [sp, #0x38]
eor	x2, x2, x25
eor	x0, x0, x2
stp	x2, x12, [sp, #0x98]
bic	x12, x10, x11
ldur	x2, [sp, #0x80]
eor	x10, x12, x2
eor	x10, x0, x10
bic	x0, x22, x26
eor	x0, x0, x9
eor	x10, x10, x0
bic	x15, x6, x24
eor	x15, x15, x13
eor	x27, x10, x15
stur	x15, [sp, #0x90]
ror	x10, x27, #0x3f
mov	w10, w10
eor	x10, x10, x19
bic	x9, x26, x9
ldur	x26, [sp, #0x18]
eor	x9, x9, x26
eor	x15, x10, x9
lsr	x15, x15, #21
bic	x2, x11, x2
eor	x19, x2, x4
bic	x3, x3, x25
ldur	x2, [sp, #0x30]
eor	x3, x3, x2
eor	x4, x19, x3
eor	x4, x4, x9
bic	x8, x14, x8
ldr	x14, [sp, #0x108]
eor	x8, x8, x14
eor	x4, x4, x8
bic	x9, x24, x13
eor	x9, x9, x28
eor	x13, x4, x9
lsl	w4, w13, #1
ldur	x11, [sp, #0x28]
bic	x2, x2, x11
eor	x11, x2, x7
eor	x7, x23, x11
ldur	x2, [sp, #0x10]
bic	x2, x26, x2
eor	x2, x2, x22
eor	x7, x7, x2
bic	x1, x14, x1
eor	x25, x1, x21
eor	x1, x7, x25
bic	x5, x28, x5
eor	x6, x5, x6
eor	x5, x1, x6
eor	x7, x4, x5
ldur	x1, [sp, #0x20]
eor	x1, x7, x1
ubfx	x1, x1, #20, #32
bic	x4, x15, x1
ldur	x21, [sp, #0xa8]
stur	x1, [sp, #0x88]
eor	x1, x21, x4
mov	x4, #0x800a
eor	x1, x1, x4
ldur	x14, [sp, #0xb0]
eor	x2, x14, x2
lsl	w23, w2, #3
stur	x23, [sp, #0x78]
ror	x2, x5, #0x3f
mov	w2, w2
eor	x24, x2, x27
ldur	x22, [sp, #0xf0]
eor	x2, x24, x22
ror	x2, x2, #0x2c
mov	w4, w2
bic	x2, x23, x4
stur	x4, [sp, #0x70]
lsl	w4, w20, #1
eor	x22, x4, x13
eor	x4, x22, x12
ror	x4, x4, #0x24
mov	w13, w4
eor	x5, x2, x13
eor	x2, x1, x5
stur	x5, [sp, #0x68]
stur	x1, [sp, #0x80]
eor	x0, x22, x0
lsl	w26, w0, #25
eor	x0, x10, x3
lsl	w4, w0, #6
bic	x0, x26, x4
ldur	x1, [sp, #0x48]
stp	x4, x26, [sp, #0x38]
eor	x1, x7, x1
ror	x1, x1, #0x3f
mov	w3, w1
eor	x1, x0, x3
eor	x0, x2, x1
stur	x1, [sp, #0x30]
ldur	x1, [sp, #0x8]
eor	x1, x7, x1
ror	x1, x1, #0x36
mov	w2, w1
eor	x1, x14, x11
lsr	x27, x1, #28
bic	x1, x2, x27
ldur	x11, [sp, #0xc8]
stp	x27, x2, [sp, #0x20]
eor	x2, x24, x11
ror	x2, x2, #0x25
mov	w12, w2
eor	x1, x1, x12
eor	x0, x0, x1
ldur	x5, [sp, #0xc0]
stur	x1, [sp, #0x18]
eor	x1, x24, x5
ubfx	x2, x1, #25, #32
ldur	x1, [sp, #0x98]
stur	x2, [sp, #0x10]
eor	x1, x22, x1
lsr	x28, x1, #9
bic	x1, x2, x28
eor	x2, x10, x19
lsr	x19, x2, #2
eor	x20, x1, x19
eor	x11, x0, x20
stur	x20, [sp, #0x8]
ror	x0, x11, #0x3f
mov	w1, w0
ldur	x26, [sp, #0x90]
eor	x0, x22, x26
lsr	x21, x0, #8
bic	x2, x12, x21
stp	x2, x11, [sp, #0xd8]
eor	x0, x10, x8
lsl	w5, w0, #15
eor	x0, x2, x5
eor	x2, x10, x9
lsr	x9, x2, #3
bic	x2, x13, x9
ldr	x4, [sp, #0x100]
eor	x4, x7, x4
ubfx	x20, x4, #19, #32
eor	x4, x2, x20
eor	x2, x0, x4
ldur	x0, [sp, #0xe8]
stur	x4, [sp, #0xd0]
eor	x0, x24, x0
ror	x0, x0, #0x32
mov	w23, w0
ldur	x4, [sp, #0xa8]
bic	x0, x4, x23
ldur	x8, [sp, #0xa0]
eor	x8, x22, x8
lsl	w10, w8, #21
eor	x8, x0, x10
eor	x2, x2, x8
eor	x6, x14, x6
lsl	w11, w6, #18
bic	x6, x3, x11
ldur	x8, [sp, #0xb8]
eor	x8, x24, x8
ror	x8, x8, #0x38
mov	w24, w8
eor	x6, x6, x24
eor	x2, x2, x6
stur	x6, [sp, #0xc8]
ldur	x6, [sp, #0xf8]
eor	x6, x7, x6
ror	x6, x6, #0x3e
mov	w26, w6
bic	x6, x19, x26
eor	x7, x14, x25
lsr	x22, x7, #23
eor	x6, x6, x22
eor	x25, x2, x6
eor	x14, x1, x25
ldur	x27, [sp, #0x70]
bic	x1, x27, x13
eor	x1, x1, x9
eor	x2, x14, x1
ror	x2, x2, #0x2c
mov	w13, w2
stp	x13, x6, [sp, #0xb8]
bic	x2, x28, x19
eor	x6, x26, x2
eor	x1, x1, x6
ldur	x8, [sp, #0x88]
bic	x2, x8, x4
eor	x2, x2, x23
eor	x1, x1, x2
ldur	x13, [sp, #0x38]
stur	x2, [sp, #0xb0]
bic	x2, x13, x3
eor	x3, x2, x11
eor	x1, x1, x3
ldur	x19, [sp, #0x20]
stur	x3, [sp, #0xa8]
bic	x2, x19, x12
eor	x7, x2, x21
eor	x1, x1, x7
stur	x7, [sp, #0x60]
lsl	w27, w1, #1
bic	x2, x23, x10
mov	x7, x15
eor	x3, x2, x7
bic	x4, x9, x20
ldur	x2, [sp, #0x78]
eor	x15, x4, x2
eor	x4, x3, x15
bic	x9, x11, x24
ldur	x23, [sp, #0x40]
eor	x9, x9, x23
eor	x4, x4, x9
stur	x9, [sp, #0x58]
bic	x9, x21, x5
ldur	x12, [sp, #0x28]
eor	x9, x9, x12
eor	x4, x4, x9
stur	x9, [sp, #0x50]
bic	x9, x26, x22
ldur	x26, [sp, #0x10]
eor	x11, x9, x26
eor	x4, x4, x11
eor	x9, x27, x4
eor	x0, x9, x0
ror	x0, x0, #0x24
mov	w21, w0
ldur	x27, [sp, #0xb8]
bic	x0, x27, x21
stur	x21, [sp, #0x48]
ror	x21, x25, #0x3f
mov	w25, w21
bic	x7, x10, x7
eor	x21, x7, x8
bic	x2, x20, x2
ldur	x27, [sp, #0x70]
eor	x7, x2, x27
eor	x2, x21, x7
bic	x8, x24, x23
eor	x13, x8, x13
eor	x2, x2, x13
bic	x5, x5, x12
eor	x10, x5, x19
eor	x2, x2, x10
bic	x5, x22, x26
eor	x5, x5, x28
eor	x2, x2, x5
eor	x23, x25, x2
eor	x8, x23, x11
lsr	x12, x8, #3
eor	x8, x0, x12
stur	x8, [sp, #0x40]
lsl	w0, w4, #1
ldur	x11, [sp, #0xe0]
eor	x0, x0, x11
eor	x4, x0, x5
ror	x4, x4, #0x3e
mov	w4, w4
ldur	x25, [sp, #0xd0]
eor	x5, x9, x25
lsr	x22, x5, #9
eor	x3, x23, x3
lsr	x3, x3, #2
bic	x5, x22, x3
stp	x3, x22, [sp, #0x100]
eor	x5, x4, x5
eor	x3, x8, x5
stur	x5, [sp, #0xf8]
eor	x5, x0, x7
ubfx	x5, x5, #20, #32
stur	x5, [sp, #0xf0]
lsl	w2, w2, #1
eor	x26, x2, x1
ldur	x19, [sp, #0x80]
eor	x25, x26, x19
bic	x1, x5, x25
eor	x2, x14, x6
ror	x2, x2, #0x32
mov	w11, w2
eor	x6, x1, x11
eor	x1, x3, x6
stur	x6, [sp, #0xe8]
eor	x2, x23, x15
lsl	w27, w2, #6
eor	x2, x0, x21
ror	x2, x2, #0x3f
mov	w5, w2
bic	x2, x27, x5
ldur	x20, [sp, #0x8]
stp	x5, x27, [sp, #0x98]
eor	x3, x26, x20
lsl	w15, w3, #18
eor	x2, x2, x15
eor	x1, x1, x2
ldur	x5, [sp, #0x68]
stur	x2, [sp, #0x90]
eor	x2, x26, x5
lsr	x5, x2, #28
ldur	x2, [sp, #0xb0]
eor	x2, x14, x2
ror	x2, x2, #0x25
mov	w6, w2
bic	x2, x5, x6
ldur	x22, [sp, #0xc0]
eor	x3, x9, x22
lsr	x3, x3, #8
eor	x2, x2, x3
eor	x21, x1, x2
lsl	w7, w21, #1
ldur	x1, [sp, #0xd8]
stp	x21, x2, [sp, #0x80]
eor	x1, x9, x1
lsl	w28, w1, #21
bic	x1, x11, x28
ldur	x27, [sp, #0x58]
eor	x2, x23, x27
lsr	x8, x2, #21
eor	x19, x1, x8
eor	x1, x0, x10
ubfx	x21, x1, #19, #32
bic	x1, x12, x21
ldur	x2, [sp, #0x30]
eor	x2, x26, x2
lsl	w10, w2, #3
eor	x2, x1, x10
eor	x1, x19, x2
stp	x2, x19, [sp, #0x70]
ldur	x2, [sp, #0x60]
eor	x2, x14, x2
ror	x2, x2, #0x38
mov	w22, w2
bic	x2, x15, x22
ldur	x20, [sp, #0xc8]
eor	x9, x9, x20
lsl	w20, w9, #25
eor	x19, x2, x20
eor	x1, x1, x19
ldur	x2, [sp, #0x50]
eor	x2, x23, x2
lsl	w9, w2, #15
bic	x2, x3, x9
eor	x0, x0, x13
ror	x0, x0, #0x36
mov	w23, w0
eor	x2, x2, x23
eor	x0, x1, x2
ldur	x1, [sp, #0x18]
stur	x2, [sp, #0x68]
eor	x1, x26, x1
lsr	x24, x1, #23
bic	x1, x4, x24
ldur	x2, [sp, #0xa8]
eor	x2, x14, x2
ubfx	x26, x2, #25, #32
eor	x2, x1, x26
eor	x1, x0, x2
stur	x2, [sp, #0x60]
eor	x2, x7, x1
stur	x2, [sp, #0x58]
bic	x0, x6, x3
eor	x3, x2, x0
lsl	w2, w3, #21
stur	x2, [sp, #0x50]
eor	x0, x0, x9
ldur	x3, [sp, #0x48]
bic	x2, x3, x12
eor	x2, x2, x21
eor	x0, x0, x2
stur	x2, [sp, #0x38]
bic	x7, x25, x11
eor	x2, x7, x28
stur	x7, [sp, #0x30]
eor	x0, x0, x2
ldur	x14, [sp, #0x98]
bic	x2, x14, x15
eor	x13, x2, x22
eor	x0, x0, x13
ldr	x12, [sp, #0x100]
bic	x2, x12, x4
eor	x2, x2, x24
eor	x4, x0, x2
stur	x2, [sp, #0x28]
ror	x0, x4, #0x3f
mov	w11, w0
bic	x0, x28, x8
ldur	x2, [sp, #0xf0]
eor	x0, x0, x2
bic	x7, x21, x10
ldur	x15, [sp, #0xb8]
eor	x21, x7, x15
eor	x7, x0, x21
stur	x0, [sp, #0x20]
bic	x0, x22, x20
ldur	x27, [sp, #0xa0]
eor	x0, x0, x27
eor	x7, x7, x0
bic	x9, x9, x23
eor	x22, x9, x5
eor	x28, x7, x22
bic	x9, x24, x26
ldr	x7, [sp, #0x108]
eor	x9, x9, x7
eor	x24, x28, x9
stur	x9, [sp, #0x18]
eor	x11, x11, x24
eor	x9, x11, x19
lsr	x19, x9, #21
ldur	x9, [sp, #0x50]
bic	x28, x9, x19
stur	x19, [sp, #0x10]
lsl	w1, w1, #1
bic	x2, x8, x2
eor	x2, x25, x2
mov	x8, #-0x7fffffff80000000
movk	x8, #0xa
eor	x19, x2, x8
bic	x2, x10, x15
eor	x15, x2, x3
eor	x3, x19, x15
bic	x2, x20, x27
eor	x2, x2, x14
eor	x3, x3, x2
bic	x5, x23, x5
eor	x6, x5, x6
eor	x3, x3, x6
bic	x5, x26, x7
eor	x10, x5, x12
eor	x3, x3, x10
eor	x23, x1, x3
eor	x1, x23, x21
ubfx	x8, x1, #20, #32
eor	x12, x28, x8
stur	x12, [sp, #0x8]
eor	x1, x23, x22
ubfx	x5, x1, #19, #32
lsl	w1, w24, #1
ldur	x21, [sp, #0x80]
eor	x28, x1, x21
eor	x1, x28, x2
lsl	w22, w1, #3
bic	x1, x5, x22
stp	x22, x5, [sp, #0xd8]
ror	x2, x3, #0x3f
mov	w2, w2
eor	x4, x2, x4
ldur	x2, [sp, #0x40]
eor	x2, x4, x2
ror	x2, x2, #0x2c
mov	w25, w2
eor	x1, x1, x25
eor	x2, x12, x1
stp	x1, x25, [sp, #0xc8]
ldur	x1, [sp, #0x88]
eor	x1, x4, x1
ror	x1, x1, #0x38
mov	w12, w1
ldur	x1, [sp, #0x58]
eor	x3, x1, x13
lsl	w5, w3, #25
bic	x3, x12, x5
ldur	x13, [sp, #0x70]
stur	x5, [sp, #0xc0]
eor	x5, x11, x13
lsl	w22, w5, #6
eor	x13, x3, x22
eor	x2, x2, x13
ldur	x7, [sp, #0x68]
stp	x13, x22, [sp, #0xb0]
eor	x3, x11, x7
lsl	w5, w3, #15
eor	x0, x23, x0
ror	x0, x0, #0x36
mov	w14, w0
bic	x0, x5, x14
eor	x3, x28, x15
lsr	x27, x3, #28
eor	x7, x0, x27
eor	x0, x2, x7
stp	x7, x14, [sp, #0xa0]
eor	x2, x28, x6
lsr	x13, x2, #23
ldur	x2, [sp, #0x90]
eor	x2, x4, x2
ubfx	x6, x2, #25, #32
bic	x2, x13, x6
ldur	x3, [sp, #0x38]
eor	x3, x1, x3
lsr	x7, x3, #9
eor	x14, x2, x7
eor	x26, x0, x14
stur	x14, [sp, #0x98]
lsl	w0, w26, #1
ldur	x24, [sp, #0x30]
eor	x2, x1, x24
ror	x2, x2, #0x24
mov	w20, w2
bic	x2, x25, x20
ldur	x3, [sp, #0x60]
eor	x3, x11, x3
lsr	x15, x3, #3
eor	x21, x2, x15
ldur	x2, [sp, #0x18]
stur	x21, [sp, #0x90]
eor	x2, x23, x2
ror	x2, x2, #0x3e
mov	w3, w2
ldur	x2, [sp, #0x78]
eor	x2, x11, x2
lsr	x9, x2, #2
bic	x2, x7, x9
eor	x11, x3, x2
eor	x2, x21, x11
stur	x11, [sp, #0x88]
eor	x25, x28, x19
bic	x11, x8, x25
ldur	x14, [sp, #0xf8]
eor	x14, x4, x14
ror	x14, x14, #0x32
mov	w19, w14
eor	x11, x11, x19
eor	x2, x2, x11
stur	x11, [sp, #0x48]
ldur	x11, [sp, #0x20]
eor	x11, x23, x11
ror	x11, x11, #0x3f
mov	w21, w11
bic	x11, x22, x21
eor	x10, x28, x10
lsl	w23, w10, #18
eor	x10, x11, x23
eor	x2, x2, x10
stur	x10, [sp, #0x40]
ldur	x10, [sp, #0xe8]
eor	x4, x4, x10
ror	x4, x4, #0x25
mov	w10, w4
bic	x4, x27, x10
ldur	x11, [sp, #0x28]
eor	x1, x1, x11
lsr	x24, x1, #8
eor	x1, x4, x24
eor	x11, x2, x1
stur	x1, [sp, #0x38]
eor	x0, x0, x11
ldur	x2, [sp, #0x10]
stur	x0, [sp, #0x30]
bic	x0, x2, x8
eor	x0, x25, x0
ldr	x8, [sp, #0x130]
eor	x22, x0, x8
ldur	x0, [sp, #0x30]
eor	x1, x0, x22
str	x1, [sp, #0x108]
bic	x1, x10, x24
eor	x0, x1, x5
stur	x1, [sp, #0x28]
bic	x4, x20, x15
ldur	x1, [sp, #0xe0]
eor	x8, x4, x1
eor	x4, x0, x8
stur	x8, [sp, #0x20]
bic	x0, x25, x19
ldur	x25, [sp, #0x50]
eor	x8, x0, x25
eor	x8, x4, x8
bic	x4, x21, x23
eor	x4, x4, x12
eor	x8, x8, x4
bic	x14, x9, x3
eor	x14, x14, x13
eor	x8, x8, x14
stur	x14, [sp, #0x18]
ror	x14, x8, #0x3f
mov	w14, w14
eor	x28, x14, x26
bic	x14, x23, x12
ldur	x12, [sp, #0xc0]
eor	x14, x14, x12
eor	x23, x28, x14
lsr	x23, x23, #21
str	x23, [sp, #0x100]
bic	x19, x19, x25
eor	x23, x19, x2
bic	x2, x15, x1
ldur	x1, [sp, #0xd8]
eor	x26, x2, x1
eor	x2, x23, x26
eor	x2, x2, x14
bic	x5, x24, x5
ldur	x15, [sp, #0xa8]
eor	x19, x5, x15
eor	x2, x2, x19
bic	x3, x3, x13
eor	x3, x3, x6
eor	x5, x2, x3
lsl	w2, w5, #1
ldur	x25, [sp, #0xd0]
bic	x1, x1, x25
eor	x13, x1, x20
eor	x14, x22, x13
ldur	x1, [sp, #0xb8]
bic	x1, x12, x1
eor	x1, x1, x21
eor	x12, x14, x1
bic	x14, x15, x27
eor	x25, x14, x10
eor	x10, x12, x25
stur	x25, [sp, #0x10]
bic	x6, x6, x7
eor	x12, x6, x9
eor	x6, x10, x12
eor	x7, x2, x6
ldur	x2, [sp, #0xc8]
eor	x2, x7, x2
ubfx	x21, x2, #20, #32
ldr	x20, [sp, #0x100]
bic	x2, x20, x21
ldr	x9, [sp, #0x108]
eor	x2, x9, x2
mov	x9, #0x8080
movk	x9, #0x8000, lsl #48
eor	x14, x2, x9
ldur	x27, [sp, #0x30]
stp	x14, x21, [sp, #0xf0]
eor	x1, x27, x1
lsl	w22, w1, #3
stur	x22, [sp, #0xe8]
ror	x1, x6, #0x3f
mov	w1, w1
eor	x20, x1, x8
ldur	x21, [sp, #0x90]
eor	x1, x20, x21
ror	x1, x1, #0x2c
mov	w25, w1
bic	x1, x22, x25
lsl	w2, w11, #1
eor	x9, x2, x5
eor	x0, x9, x0
ror	x0, x0, #0x24
mov	w15, w0
eor	x6, x1, x15
eor	x0, x14, x6
stp	x6, x25, [sp, #0xd8]
stur	x14, [sp, #0xf0]
eor	x1, x9, x4
lsl	w14, w1, #25
eor	x1, x28, x26
lsl	w2, w1, #6
bic	x1, x14, x2
stp	x2, x14, [sp, #0x78]
ldur	x14, [sp, #0x8]
eor	x2, x7, x14
ror	x2, x2, #0x3f
mov	w24, w2
eor	x1, x1, x24
eor	x0, x0, x1
stur	x1, [sp, #0x70]
ldur	x1, [sp, #0xb0]
eor	x1, x7, x1
ror	x1, x1, #0x36
mov	w4, w1
eor	x1, x27, x13
lsr	x2, x1, #28
bic	x1, x4, x2
ldur	x26, [sp, #0x48]
stp	x2, x4, [sp, #0x60]
eor	x2, x20, x26
ror	x2, x2, #0x25
mov	w26, w2
eor	x13, x1, x26
eor	x0, x0, x13
ldur	x21, [sp, #0x40]
eor	x1, x20, x21
ubfx	x6, x1, #25, #32
ldur	x22, [sp, #0x20]
stp	x6, x13, [sp, #0x50]
eor	x1, x9, x22
lsr	x14, x1, #9
bic	x1, x6, x14
stur	x14, [sp, #0x8]
eor	x2, x28, x23
lsr	x10, x2, #2
eor	x1, x1, x10
eor	x21, x0, x1
ror	x0, x21, #0x3f
stp	x21, x1, [sp, #0xc8]
mov	w5, w0
ldur	x8, [sp, #0x18]
eor	x0, x9, x8
lsr	x23, x0, #8
bic	x11, x26, x23
eor	x0, x28, x19
lsl	w13, w0, #15
eor	x0, x11, x13
eor	x1, x28, x3
lsr	x4, x1, #3
bic	x1, x15, x4
ldur	x2, [sp, #0xa0]
eor	x2, x7, x2
ubfx	x3, x2, #19, #32
eor	x1, x1, x3
eor	x0, x0, x1
stur	x1, [sp, #0xc0]
ldur	x1, [sp, #0x88]
eor	x1, x20, x1
ror	x1, x1, #0x32
mov	w21, w1
ldr	x28, [sp, #0x108]
bic	x1, x28, x21
ldur	x2, [sp, #0x28]
eor	x2, x9, x2
lsl	w8, w2, #21
eor	x2, x1, x8
stur	x1, [sp, #0x48]
eor	x0, x0, x2
eor	x1, x27, x12
lsl	w22, w1, #18
bic	x1, x24, x22
ldur	x2, [sp, #0x38]
eor	x2, x20, x2
ror	x2, x2, #0x38
mov	w9, w2
eor	x2, x1, x9
eor	x1, x0, x2
ldur	x0, [sp, #0x98]
stur	x2, [sp, #0x40]
eor	x0, x7, x0
ror	x0, x0, #0x3e
mov	w0, w0
bic	x2, x10, x0
ldur	x25, [sp, #0x10]
eor	x6, x27, x25
lsr	x20, x6, #23
eor	x27, x2, x20
eor	x7, x1, x27
stur	x27, [sp, #0x38]
eor	x14, x5, x7
ldur	x1, [sp, #0x8]
bic	x1, x1, x10
eor	x1, x0, x1
eor	x2, x14, x1
ror	x2, x2, #0x32
mov	w2, w2
ldur	x25, [sp, #0xe0]
stur	x2, [sp, #0xb8]
bic	x2, x25, x15
eor	x2, x2, x4
eor	x1, x2, x1
ldur	x15, [sp, #0xf8]
stur	x2, [sp, #0x30]
bic	x2, x15, x28
eor	x28, x2, x21
eor	x1, x1, x28
ldur	x19, [sp, #0x78]
bic	x2, x19, x24
eor	x12, x2, x22
eor	x2, x1, x12
ldur	x1, [sp, #0x60]
stp	x12, x28, [sp, #0x20]
bic	x5, x1, x26
eor	x24, x5, x23
eor	x28, x2, x24
lsl	w5, w28, #1
bic	x2, x21, x8
ldr	x27, [sp, #0x100]
eor	x6, x2, x27
bic	x4, x4, x3
ldur	x2, [sp, #0xe8]
eor	x4, x4, x2
eor	x12, x6, x4
stp	x4, x6, [sp, #0x10]
bic	x4, x22, x9
ldur	x10, [sp, #0x80]
eor	x4, x4, x10
eor	x6, x12, x4
bic	x21, x23, x13
ldur	x12, [sp, #0x68]
eor	x26, x21, x12
eor	x21, x6, x26
bic	x0, x0, x20
ldur	x6, [sp, #0x50]
eor	x22, x0, x6
eor	x21, x21, x22
eor	x5, x5, x21
eor	x0, x5, x11
lsl	w0, w0, #21
ldur	x11, [sp, #0xb8]
bic	x23, x11, x0
stur	x0, [sp, #0xb0]
ror	x0, x7, #0x3f
mov	w7, w0
bic	x0, x8, x27
eor	x15, x0, x15
bic	x0, x3, x2
eor	x11, x0, x25
eor	x2, x15, x11
bic	x0, x9, x10
eor	x0, x0, x19
eor	x2, x2, x0
bic	x3, x13, x12
eor	x1, x3, x1
eor	x2, x2, x1
bic	x3, x20, x6
ldur	x6, [sp, #0x8]
eor	x8, x3, x6
eor	x2, x2, x8
eor	x6, x7, x2
eor	x3, x6, x4
lsr	x19, x3, #21
eor	x20, x23, x19
stur	x20, [sp, #0xa0]
stur	x19, [sp, #0xa8]
eor	x3, x6, x22
lsr	x3, x3, #3
lsl	w4, w21, #1
ldur	x21, [sp, #0xc8]
eor	x21, x4, x21
eor	x1, x21, x1
ubfx	x25, x1, #19, #32
bic	x1, x3, x25
stur	x3, [sp, #0x8]
lsl	w2, w2, #1
eor	x23, x2, x28
ldur	x20, [sp, #0x70]
eor	x2, x23, x20
lsl	w2, w2, #3
eor	x1, x1, x2
ldur	x20, [sp, #0xa0]
stp	x2, x25, [sp, #0x90]
eor	x2, x20, x1
ldur	x9, [sp, #0xd0]
stur	x1, [sp, #0x88]
eor	x1, x23, x9
lsl	w1, w1, #18
eor	x3, x14, x24
ror	x3, x3, #0x38
mov	w7, w3
bic	x3, x1, x7
ldur	x4, [sp, #0x40]
eor	x4, x5, x4
lsl	w20, w4, #25
eor	x3, x3, x20
stp	x20, x7, [sp, #0x78]
eor	x4, x2, x3
ldur	x27, [sp, #0x38]
stur	x3, [sp, #0x70]
eor	x2, x5, x27
lsr	x2, x2, #8
eor	x3, x6, x26
lsl	w9, w3, #15
bic	x7, x2, x9
stur	x9, [sp, #0x68]
eor	x0, x21, x0
ror	x0, x0, #0x36
mov	w3, w0
eor	x9, x7, x3
eor	x0, x4, x9
stur	x9, [sp, #0x60]
eor	x4, x21, x8
ror	x4, x4, #0x3e
mov	w9, w4
ldur	x13, [sp, #0x58]
eor	x4, x23, x13
lsr	x13, x4, #23
bic	x4, x9, x13
ldur	x12, [sp, #0x20]
eor	x7, x14, x12
ubfx	x25, x7, #25, #32
eor	x8, x4, x25
eor	x24, x0, x8
stur	x8, [sp, #0x58]
lsl	w12, w24, #1
ldur	x7, [sp, #0xf0]
eor	x8, x23, x7
eor	x0, x21, x11
ubfx	x10, x0, #20, #32
bic	x0, x19, x10
eor	x0, x8, x0
ldr	x11, [sp, #0x168]
eor	x11, x0, x11
ldur	x22, [sp, #0x30]
stur	x11, [sp, #0x50]
eor	x0, x14, x22
ror	x0, x0, #0x2c
mov	w19, w0
ldur	x0, [sp, #0x90]
bic	x4, x0, x19
ldur	x0, [sp, #0x48]
eor	x0, x5, x0
ror	x0, x0, #0x24
mov	w0, w0
eor	x7, x4, x0
eor	x4, x11, x7
stur	x7, [sp, #0x48]
ldur	x7, [sp, #0x10]
eor	x7, x6, x7
lsl	w11, w7, #6
bic	x7, x20, x11
eor	x15, x21, x15
ror	x15, x15, #0x3f
mov	w22, w15
eor	x7, x7, x22
eor	x4, x4, x7
stur	x7, [sp, #0x40]
ldur	x7, [sp, #0xd8]
eor	x7, x23, x7
lsr	x21, x7, #28
bic	x7, x3, x21
ldur	x28, [sp, #0x28]
eor	x14, x14, x28
ror	x14, x14, #0x25
mov	w26, w14
eor	x20, x7, x26
eor	x14, x4, x20
ldur	x4, [sp, #0xc0]
eor	x4, x5, x4
lsr	x7, x4, #9
bic	x5, x25, x7
ldur	x4, [sp, #0x18]
eor	x4, x6, x4
lsr	x4, x4, #2
eor	x5, x5, x4
eor	x15, x14, x5
stur	x5, [sp, #0x38]
eor	x12, x12, x15
bic	x5, x13, x25
eor	x25, x5, x7
eor	x5, x12, x25
ror	x5, x5, #0x3e
mov	w5, w5
stur	x5, [sp, #0x30]
bic	x6, x19, x0
ldur	x5, [sp, #0x8]
eor	x14, x6, x5
bic	x6, x7, x4
eor	x23, x9, x6
eor	x7, x14, x23
stp	x23, x14, [sp, #0x20]
bic	x6, x10, x8
ldur	x27, [sp, #0xb8]
eor	x6, x6, x27
eor	x7, x7, x6
bic	x14, x11, x22
eor	x28, x14, x1
eor	x7, x7, x28
bic	x14, x21, x26
eor	x14, x14, x2
eor	x7, x7, x14
stur	x14, [sp, #0x18]
lsl	w14, w7, #1
eor	x14, x14, x24
bic	x0, x0, x5
ldur	x24, [sp, #0x98]
eor	x23, x0, x24
eor	x0, x14, x23
lsr	x0, x0, #9
stur	x0, [sp, #0x10]
bic	x5, x26, x2
ldur	x0, [sp, #0x68]
eor	x2, x5, x0
eor	x23, x2, x23
bic	x2, x8, x27
ldur	x26, [sp, #0xb0]
eor	x8, x2, x26
eor	x23, x23, x8
bic	x1, x22, x1
ldur	x8, [sp, #0x80]
eor	x27, x1, x8
eor	x1, x23, x27
stur	x27, [sp, #0x8]
bic	x4, x4, x9
eor	x27, x4, x13
eor	x13, x1, x27
ror	x1, x13, #0x3f
mov	w1, w1
ldur	x4, [sp, #0xa8]
bic	x4, x26, x4
eor	x10, x4, x10
ldur	x4, [sp, #0x90]
bic	x4, x24, x4
eor	x9, x4, x19
mov	x24, x10
eor	x4, x24, x9
ldur	x26, [sp, #0x78]
bic	x8, x8, x26
eor	x11, x8, x11
eor	x4, x4, x11
bic	x0, x0, x3
eor	x19, x0, x21
eor	x0, x4, x19
eor	x0, x0, x25
eor	x10, x1, x0
ldur	x1, [sp, #0xa0]
eor	x1, x10, x1
lsr	x8, x1, #2
ldur	x1, [sp, #0x10]
bic	x3, x1, x8
ldur	x23, [sp, #0x30]
eor	x3, x23, x3
ldr	x1, [sp, #0x1a0]
str	x3, [x1, #0xc0]
lsl	w0, w0, #1
eor	x4, x0, x7
eor	x0, x4, x20
lsr	x0, x0, #23
bic	x7, x23, x0
ror	x3, x15, #0x3f
mov	w3, w3
eor	x22, x3, x13
eor	x3, x22, x28
ubfx	x3, x3, #25, #32
eor	x7, x7, x3
str	x7, [x1, #0xb0]
eor	x7, x12, x11
ror	x7, x7, #0x36
mov	w28, w7
ldur	x25, [sp, #0x48]
eor	x7, x4, x25
lsr	x11, x7, #28
bic	x7, x28, x11
eor	x6, x22, x6
ror	x6, x6, #0x25
mov	w21, w6
eor	x6, x7, x21
str	x6, [x1, #0x78]
eor	x2, x14, x2
ror	x2, x2, #0x24
mov	w13, w2
ldur	x2, [sp, #0x58]
eor	x2, x10, x2
lsr	x26, x2, #3
bic	x2, x13, x26
eor	x6, x12, x19
ubfx	x25, x6, #19, #32
eor	x2, x2, x25
str	x2, [x1, #0x40]
eor	x2, x12, x9
ubfx	x20, x2, #20, #32
ldur	x6, [sp, #0x50]
eor	x19, x4, x6
bic	x6, x20, x19
ldur	x9, [sp, #0x20]
eor	x2, x22, x9
ror	x2, x2, #0x32
mov	w2, w2
eor	x6, x6, x2
str	x6, [x1, #0x20]
eor	x5, x14, x5
lsl	w7, w5, #21
ldur	x15, [sp, #0x70]
eor	x5, x10, x15
lsr	x9, x5, #21
bic	x5, x7, x9
eor	x5, x5, x20
str	x5, [x1, #0x8]
bic	x5, x8, x23
eor	x5, x5, x0
str	x5, [x1, #0xb8]
ldur	x15, [sp, #0x10]
bic	x5, x3, x15
eor	x5, x5, x8
str	x5, [x1, #0xa0]
eor	x5, x14, x27
lsr	x5, x5, #8
bic	x8, x21, x5
ldur	x6, [sp, #0x60]
eor	x6, x10, x6
lsl	w6, w6, #15
eor	x8, x8, x6
str	x8, [x1, #0x90]
bic	x8, x5, x6
eor	x8, x8, x28
str	x8, [x1, #0x88]
bic	x6, x6, x28
eor	x6, x6, x11
str	x6, [x1, #0x80]
ldur	x6, [sp, #0x88]
eor	x6, x10, x6
lsl	w23, w6, #6
eor	x6, x12, x24
ror	x6, x6, #0x3f
mov	w12, w6
bic	x8, x23, x12
ldur	x6, [sp, #0x38]
eor	x6, x4, x6
lsl	w6, w6, #18
eor	x8, x8, x6
str	x8, [x1, #0x70]
bic	x10, x12, x6
ldur	x8, [sp, #0x18]
eor	x8, x22, x8
ror	x8, x8, #0x38
mov	w8, w8
eor	x10, x10, x8
str	x10, [x1, #0x68]
ldur	x28, [sp, #0x8]
eor	x10, x14, x28
lsl	w10, w10, #25
bic	x14, x8, x10
eor	x14, x14, x23
str	x14, [x1, #0x58]
bic	x14, x10, x23
eor	x12, x14, x12
str	x12, [x1, #0x50]
ldur	x12, [sp, #0x28]
eor	x12, x22, x12
ror	x12, x12, #0x2c
mov	w12, w12
bic	x14, x12, x13
eor	x14, x14, x26
str	x14, [x1, #0x48]
bic	x14, x26, x25
ldur	x22, [sp, #0x40]
eor	x4, x4, x22
lsl	w4, w4, #3
eor	x14, x14, x4
str	x14, [x1, #0x38]
bic	x14, x25, x4
eor	x14, x14, x12
str	x14, [x1, #0x30]
bic	x14, x2, x7
eor	x14, x14, x9
str	x14, [x1, #0x10]
bic	x0, x0, x3
eor	x0, x0, x15
str	x0, [x1, #0xa8]
bic	x0, x11, x21
eor	x0, x0, x5
str	x0, [x1, #0x98]
bic	x0, x6, x8
eor	x0, x0, x10
str	x0, [x1, #0x60]
bic	x0, x4, x12
eor	x0, x0, x13
str	x0, [x1, #0x28]
bic	x0, x19, x2
eor	x0, x0, x7
str	x0, [x1, #0x18]
bic	x0, x9, x20
eor	x0, x19, x0
mov	x1, #-0x7fffffff80000000
movk	x1, #0x8008
eor	x0, x0, x1
ldr	x1, [sp, #0x1a8]
ldur	x4, [sp]
str	x0, [x1, w4, uxtw]
add	sp, sp, #0x1b0
ldp	x27, x28, [sp, #0x40]
ldp	x25, x26, [sp, #0x30]
ldp	x23, x24, [sp, #0x20]
ldp	x21, x22, [sp, #0x10]
ldp	x19, x20, [sp]
ldp	x29, x30, [sp, #0x50]
add	sp, sp, #0x60
ret
9: brk #1
