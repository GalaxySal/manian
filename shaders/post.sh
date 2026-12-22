//#vary
float4 v_uv;
//#common
float luma(float3 c){ return dot(c,float3(0.299,0.587,0.114)); }
float2 lim(float2 uv){ return min(uv,pc[0].xy-pc[0].zw*0.5); }
//#vs
o_pos=float4(a_pos.xy,0.5,1.0); v_uv=float4(a_uv,0.0,0.0);
//#ps
#if defined(BRIGHT)
float2 uv=v_uv.xy*pc[0].xy; float2 t=pc[0].zw;
float4 a=TEX0(tex0,lim(uv+t*float2(-1.0,-1.0))),b=TEX0(tex0,lim(uv+t*float2(1.0,-1.0))),c=TEX0(tex0,lim(uv+t*float2(-1.0,1.0))),d=TEX0(tex0,lim(uv+t*float2(1.0,1.0)));
float4 s=(a+b+c+d)*0.25; float k=s.a+saturate(luma(s.rgb)-0.86)*0.8;
o_col=float4(s.rgb*s.rgb*k,1.0);
#elif defined(BLUR)
float2 t=pc[1].xy; float3 s=TEX0(tex0,v_uv.xy).rgb*0.227;
s+=(TEX0(tex0,v_uv.xy+t*1.385).rgb+TEX0(tex0,v_uv.xy-t*1.385).rgb)*0.316;
s+=(TEX0(tex0,v_uv.xy+t*3.231).rgb+TEX0(tex0,v_uv.xy-t*3.231).rgb)*0.0703;
o_col=float4(s,1.0);
#else
float2 uv=v_uv.xy*pc[0].xy; float2 t=pc[0].zw;
uv=lim(max(uv+sin(v_uv.yx*float2(19.0,15.0)+pc[2].w*float2(1.9,1.5))*pc[2].z,t));
float3 m=TEX0(tex0,uv).rgb;
float3 nw=TEX0(tex0,lim(uv+t*float2(-0.5,-0.5))).rgb,ne=TEX0(tex0,lim(uv+t*float2(0.5,-0.5))).rgb,sw=TEX0(tex0,lim(uv+t*float2(-0.5,0.5))).rgb,se=TEX0(tex0,lim(uv+t*float2(0.5,0.5))).rgb;
float a=luma(nw),b=luma(ne),c=luma(sw),d=luma(se),l=luma(m);
float lo=min(l,min(min(a,b),min(c,d))),hi=max(l,max(max(a,b),max(c,d)));
if(pc[4].z>0.5&&hi-lo>max(0.04,hi*0.11)){
  float2 dir=float2((c+d)-(a+b),(a+c)-(b+d)); float k=1.0/(min(abs(dir.x),abs(dir.y))+max((a+b+c+d)*0.03,0.008));
  dir=clamp(dir*k,-6.0,6.0)*t;
  float3 x=(TEX0(tex0,lim(uv-dir*0.1667)).rgb+TEX0(tex0,lim(uv+dir*0.1667)).rgb)*0.5;
  float3 y=x*0.5+(TEX0(tex0,lim(uv-dir*0.5)).rgb+TEX0(tex0,lim(uv+dir*0.5)).rgb)*0.25;
  float ly=luma(y); m=(ly<lo||ly>hi)?x:y;
} else m=saturate(m+(m-(nw+ne+sw+se)*0.25)*pc[2].x);
m+=TEX0(tex1,v_uv.xy).rgb*pc[4].x;
float g=luma(m); m=lerp(float3(g,g,g),m,pc[2].y);
m=lerp(m,m*m*(3.0-2.0*m),0.28);
float2 q=v_uv.xy-0.5; m*=1.0-dot(q,q)*0.32;
m=pow(saturate(m),float3(pc[4].y,pc[4].y,pc[4].y));
m=lerp(m,pc[3].rgb,pc[3].a);
o_col=float4(m,1.0);
#endif
