//#vary
float4 v_rel;
float4 v_uv;
float4 v_col;
//#common
SKYLIB
//#vs
float3 rel=float3(dot(vc[6],float4(a_pos,1.0)),dot(vc[7],float4(a_pos,1.0)),dot(vc[8],float4(a_pos,1.0)));
o_pos=float4(dot(vc[0],float4(rel,1.0)),dot(vc[1],float4(rel,1.0)),dot(vc[2],float4(rel,1.0)),dot(vc[3],float4(rel,1.0)));
v_rel=float4(rel,length(rel)); v_uv=float4(rel.x+vc[5].x,rel.z+vc[5].z,vc[12].x,0.0); v_col=a_col;
//#ps
float3 view=v_rel.xyz/max(v_rel.w,0.001); float t=v_uv.z; float2 p=v_uv.xy;
float2 a=TEX(tex5,p*0.013+float2(t*0.011,t*0.006)).gb-0.5; float2 b=TEX(tex5,p*0.047+float2(-t*0.017,t*0.013)).gb-0.5; float2 e=TEX(tex5,p*0.0021+float2(t*0.002,0.0)).gb-0.5;
float2 g=TEX(tex5,p*0.16+float2(t*0.031,-t*0.027)).gb-0.5; float2 k=TEX(tex5,p*0.43+float2(-t*0.06,t*0.05)).gb-0.5;
float calm=saturate(1.0-v_rel.w*0.0006)*0.7+0.3; float fine=saturate(1.0-v_rel.w*0.012);
float2 sl=(a*0.4+b*0.6+e*0.25)*calm+(g*0.75+k*0.6*fine)*saturate(1.0-v_rel.w*0.003);
float3 n=normalize(float3(sl.x,1.0,sl.y));
float depth=v_col.r; float f=0.02+0.6*pow(1.0-saturate(-dot(view,n)),4.0);
float3 r=reflect(view,n); r.y=abs(r.y)+0.12;
float3 deep=float3(0.006,0.045,0.075); float3 shallow=float3(0.03,0.16,0.16);
float3 body=lerp(shallow,deep,saturate(depth*1.7))*(pc[1].rgb*0.35+pc[10].rgb*1.4);
float3 c=lerp(body,skyColor(normalize(r)),f);
float3 hv=normalize(pc[0].xyz-view); float sp=pow(saturate(dot(n,hv)),420.0);
c+=pc[1].rgb*sp*3.0;
float foam=saturate((TEX(tex5,p*0.11+float2(t*0.02,-t*0.03)).r-0.35-depth*7.0+0.25*sin(t*0.8+depth*60.0))*3.0)*step(depth,0.16);
c=lerp(c,(pc[1].rgb*0.5+pc[10].rgb)*0.75,foam*0.8);
float fog=1.0-exp(-v_rel.w*pc[4].w-max(v_rel.w-9000.0,0.0)*0.0007);
c=lerp(c,skyColor(normalize(float3(view.x,0.015,view.z))),fog);
if(pc[11].y>0.5){
  float3 m=normalize(float3(sl.x*1.6,1.0,sl.y*1.6)); float up=saturate(dot(view,m)); float w=smoothstep(0.58,0.86,up);
  float3 above=pc[2].rgb*2.6+pc[1].rgb*(0.35+3.0*pow(saturate(dot(normalize(view+float3(sl.x,0.0,sl.y)*0.9),pc[0].xyz)),60.0));
  c=lerp(pc[4].rgb*0.8,above,w); float rip=saturate(1.0-abs(a.x+b.y+g.x*0.7)*3.2); c+=above*(rip*rip*rip*0.5*(0.25+0.75*up));
  c=lerp(c,skyColor(normalize(view)),1.0-exp(-v_rel.w*pc[4].w));
  o_col=float4(tone(c),1.0);
} else o_col=float4(tone(c),saturate(0.62+depth*3.0+f+foam+fog));
