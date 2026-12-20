#include <stdio.h>
#include <stdlib.h>
#include <time.h>
static char buf[65536];
void cranelift_loop8_0(void*,long);
void cranelift_loop4096_0(void*,long);
void cranelift_final_0(void*,long);
void cranelift_loop8_2(void*,long);
void cranelift_loop4096_2(void*,long);
void cranelift_final_2(void*,long);
void cranelift_loop8_4(void*,long);
void cranelift_loop4096_4(void*,long);
void cranelift_final_4(void*,long);
void cranelift_loop8_6(void*,long);
void cranelift_loop4096_6(void*,long);
void cranelift_final_6(void*,long);
void cranelift_loop8_8(void*,long);
void cranelift_loop4096_8(void*,long);
void cranelift_final_8(void*,long);
void cranelift_loop8_10(void*,long);
void cranelift_loop4096_10(void*,long);
void cranelift_final_10(void*,long);
void cranelift_loop8_12(void*,long);
void cranelift_loop4096_12(void*,long);
void cranelift_final_12(void*,long);
void cranelift_loop8_14(void*,long);
void cranelift_loop4096_14(void*,long);
void cranelift_final_14(void*,long);
void llvm_loop8_0(void*,long);
void llvm_loop4096_0(void*,long);
void llvm_final_0(void*,long);
void llvm_loop8_2(void*,long);
void llvm_loop4096_2(void*,long);
void llvm_final_2(void*,long);
void llvm_loop8_4(void*,long);
void llvm_loop4096_4(void*,long);
void llvm_final_4(void*,long);
void llvm_loop8_6(void*,long);
void llvm_loop4096_6(void*,long);
void llvm_final_6(void*,long);
void llvm_loop8_8(void*,long);
void llvm_loop4096_8(void*,long);
void llvm_final_8(void*,long);
void llvm_loop8_10(void*,long);
void llvm_loop4096_10(void*,long);
void llvm_final_10(void*,long);
void llvm_loop8_12(void*,long);
void llvm_loop4096_12(void*,long);
void llvm_final_12(void*,long);
void llvm_loop8_14(void*,long);
void llvm_loop4096_14(void*,long);
void llvm_final_14(void*,long);
struct{const char*k,*v;int n,pad;void(*f)(void*,long);}T[]={{"loop","cranelift",8,0,cranelift_loop8_0},{"loop","cranelift",4096,0,cranelift_loop4096_0},{"final","cranelift",1,0,cranelift_final_0},{"loop","cranelift",8,2,cranelift_loop8_2},{"loop","cranelift",4096,2,cranelift_loop4096_2},{"final","cranelift",1,2,cranelift_final_2},{"loop","cranelift",8,4,cranelift_loop8_4},{"loop","cranelift",4096,4,cranelift_loop4096_4},{"final","cranelift",1,4,cranelift_final_4},{"loop","cranelift",8,6,cranelift_loop8_6},{"loop","cranelift",4096,6,cranelift_loop4096_6},{"final","cranelift",1,6,cranelift_final_6},{"loop","cranelift",8,8,cranelift_loop8_8},{"loop","cranelift",4096,8,cranelift_loop4096_8},{"final","cranelift",1,8,cranelift_final_8},{"loop","cranelift",8,10,cranelift_loop8_10},{"loop","cranelift",4096,10,cranelift_loop4096_10},{"final","cranelift",1,10,cranelift_final_10},{"loop","cranelift",8,12,cranelift_loop8_12},{"loop","cranelift",4096,12,cranelift_loop4096_12},{"final","cranelift",1,12,cranelift_final_12},{"loop","cranelift",8,14,cranelift_loop8_14},{"loop","cranelift",4096,14,cranelift_loop4096_14},{"final","cranelift",1,14,cranelift_final_14},{"loop","llvm",8,0,llvm_loop8_0},{"loop","llvm",4096,0,llvm_loop4096_0},{"final","llvm",1,0,llvm_final_0},{"loop","llvm",8,2,llvm_loop8_2},{"loop","llvm",4096,2,llvm_loop4096_2},{"final","llvm",1,2,llvm_final_2},{"loop","llvm",8,4,llvm_loop8_4},{"loop","llvm",4096,4,llvm_loop4096_4},{"final","llvm",1,4,llvm_final_4},{"loop","llvm",8,6,llvm_loop8_6},{"loop","llvm",4096,6,llvm_loop4096_6},{"final","llvm",1,6,llvm_final_6},{"loop","llvm",8,8,llvm_loop8_8},{"loop","llvm",4096,8,llvm_loop4096_8},{"final","llvm",1,8,llvm_final_8},{"loop","llvm",8,10,llvm_loop8_10},{"loop","llvm",4096,10,llvm_loop4096_10},{"final","llvm",1,10,llvm_final_10},{"loop","llvm",8,12,llvm_loop8_12},{"loop","llvm",4096,12,llvm_loop4096_12},{"final","llvm",1,12,llvm_final_12},{"loop","llvm",8,14,llvm_loop8_14},{"loop","llvm",4096,14,llvm_loop4096_14},{"final","llvm",1,14,llvm_final_14}};
int main(){for(int i=0;i<(int)(sizeof T/sizeof*T);i++){long it=T[i].k[0]=='f'?2000000:16000000/T[i].n;double b=1e9;
for(int r=0;r<15;r++){struct timespec a,z;clock_gettime(CLOCK_MONOTONIC,&a);T[i].f(buf,it);clock_gettime(CLOCK_MONOTONIC,&z);double t=((z.tv_sec-a.tv_sec)*1e9+z.tv_nsec-a.tv_nsec)/it/T[i].n;if(t<b)b=t;}
printf("%-6s %-10s n=%-5d pad=%-3d %8.3f ns\n",T[i].k,T[i].v,T[i].n,T[i].pad,b);}}
