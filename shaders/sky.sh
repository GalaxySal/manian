//#vary
float4 v_dir;
//#common
SKYLIB
//#vs
o_pos=float4(a_pos.xy,0.999999,1.0);
v_dir=float4(vc[15].xyz*a_pos.x+vc[16].xyz*a_pos.y+vc[17].xyz,1.0);
//#ps
float3 d=normalize(v_dir.xyz);
float3 c=skyColor(d);
float s=dot(d,pc[0].xyz);
float disc=smoothstep(0.99985,0.99995,s);
float h=max(d.y,0.0);
if(d.y>0.012&&pc[11].y<0.5){
  float2 uv=d.xz/(d.y+0.09)*0.16; float tm=pc[6].w*0.0011;
  float a=TEX0(tex5,uv+float2(tm,tm*0.4)).r*0.55+TEX0(tex5,uv*2.7+float2(-tm,tm)).r*0.3+TEX0(tex5,uv*7.1+float2(tm*2.0,0.0)).r*0.15;
  float cover=pc[11].x; float m=smoothstep(1.0-cover-0.12,1.0-cover+0.22,a)*saturate(h*9.0);
  float edge=TEX0(tex5,uv+pc[0].xz*0.02+float2(tm,tm*0.4)).r;
  float3 lit=pc[1].rgb*(0.16+0.3*saturate(a-edge+0.4))+pc[10].rgb*0.75+pc[5].rgb*pow(saturate(s),4.0)*0.6;
  lit*=1.0-pc[11].x*0.35;
  c=lerp(c,lit,m*0.9); disc*=1.0-m;
  float2 sg=d.xz/(d.y+0.4)*90.0; float2 id=floor(sg); float r=frac(sin(dot(id,float2(127.1,311.7)))*43758.5453);
  float2 fp=frac(sg)-0.5; c+=float3(0.8,0.88,1.0)*(step(0.985,r)*saturate(1.0-dot(fp,fp)*24.0)*pc[7].y*(1.0-m)*0.5);
}
disc*=1.0-pc[11].y; c+=pc[1].rgb*disc*6.0;
float moon=smoothstep(0.9996,0.99975,dot(d,normalize(float3(-pc[0].x,0.55,-pc[0].z))))*pc[7].y*(1.0-pc[11].y);
c+=float3(0.75,0.8,0.9)*moon*1.4;
o_col=float4(tone(c),saturate(disc+moon*0.35));
