/* Compile on the Mac: clang -O2 pixdiff.c -framework CoreGraphics -framework ImageIO -framework CoreFoundation -o pixdiff */
#include <CoreGraphics/CoreGraphics.h>
#include <ImageIO/ImageIO.h>
#include <CoreFoundation/CoreFoundation.h>
#include <string.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <math.h>
static void fail(void){fputs("Could not read matching images\n", stderr); exit(1);}
static unsigned char *pixels(const char*path,size_t*w,size_t*h){
  CFURLRef u=CFURLCreateFromFileSystemRepresentation(NULL,(const uint8_t*)path,strlen(path),0);
  CGImageSourceRef src=CGImageSourceCreateWithURL(u,NULL); if(!src)fail();
  CGImageRef img=CGImageSourceCreateImageAtIndex(src,0,NULL); if(!img)fail();
  *w=CGImageGetWidth(img); *h=CGImageGetHeight(img); unsigned char*b=calloc(4*(*w), *h); if(!b)fail();
  CGColorSpaceRef cs=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
  CGContextRef ctx=CGBitmapContextCreate(b,*w,*h,8,4*(*w),cs,kCGImageAlphaPremultipliedLast|kCGBitmapByteOrder32Big);
  if(!ctx)fail(); CGContextSetBlendMode(ctx,kCGBlendModeCopy); CGContextDrawImage(ctx,CGRectMake(0,0,*w,*h),img);
  CGContextRelease(ctx);CGColorSpaceRelease(cs);CGImageRelease(img);CFRelease(src);CFRelease(u); return b;
}
int main(int argc,char**argv){
  if(argc!=3)return 1;
  size_t w,h,x,y; unsigned char*a=pixels(argv[1],&w,&h),*b=pixels(argv[2],&x,&y);if(x!=w||y!=h)fail();
  size_t n=w*h, changed=0,over2=0,over8=0,over32=0;unsigned max=0;uint64_t absum=0,sq=0;
  for(size_t i=0;i<n;++i){unsigned m=0;for(int c=0;c<3;c++){unsigned d=(unsigned)abs((int)a[4*i+c]-(int)b[4*i+c]);absum+=d;sq+=d*d;if(d>m)m=d;}if(m>max)max=m;changed+=m>0;over2+=m>2;over8+=m>8;over32+=m>32;}
  printf("%zu,%zu,%zu,%zu,%zu,%zu,%.7f,%.7f,%u\n", n,changed,n-changed,over2,over8,over32,(double)absum/(3*n),sqrt((double)sq/(3*n)),max);
  free(a);free(b);return 0;
}
