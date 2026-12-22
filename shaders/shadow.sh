//#vary
float4 v_a;
//#common
//#vs
float3 lp=a_pos; float3 rel;
#if defined(SKINNED)
  // Legs are about as thin as one texel of the map, so casters are padded a little.
  lp+=(a_nrm.xyz*2.0-1.0)*0.032;
  float3 p=float3(0.0,0.0,0.0);
  for(int i=0;i<4;i++){
    int b=int(a_bone[i]*255.0+0.5)*3; float w=a_wgt[i];
    p+=w*float3(dot(vb[b],float4(lp,1.0)),dot(vb[b+1],float4(lp,1.0)),dot(vb[b+2],float4(lp,1.0)));
  }
  lp=p;
#endif
#if defined(INSTANCED)
  rel=float3(dot(i_r0,float4(lp,1.0)),dot(i_r1,float4(lp,1.0)),dot(i_r2,float4(lp,1.0)))+vc[13].xyz;
#else
  rel=float3(dot(vc[6],float4(lp,1.0)),dot(vc[7],float4(lp,1.0)),dot(vc[8],float4(lp,1.0)));
#endif
o_pos=float4(dot(vc[9],float4(rel,1.0)),dot(vc[10],float4(rel,1.0)),dot(vc[11],float4(rel,1.0)),1.0);
o_pos.z=max(o_pos.z,0.0);
v_a=float4(a_uv,o_pos.z,1.0);
//#ps
#if defined(CUTOUT)
if(TEX(tex0,v_a.xy).a<0.42) discard;
#endif
o_col=float4(v_a.z,0.0,0.0,1.0);
