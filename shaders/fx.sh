//#vary
float4 v_uv;
float4 v_col;
float4 v_rel;
//#common
//#vs
o_pos=float4(dot(vc[0],float4(a_pos,1.0)),dot(vc[1],float4(a_pos,1.0)),dot(vc[2],float4(a_pos,1.0)),dot(vc[3],float4(a_pos,1.0)));
v_uv=float4(a_uv,a_nrm.x,0.0); v_col=a_col; v_rel=float4(a_pos,1.0);
//#ps
float2 q=v_uv.xy*2.0-1.0; float r=saturate(1.0-dot(q,q));
float a=v_uv.z>0.5?r*r:saturate(1.0-abs(q.x));
#if defined(SMOKE)
a*=0.55+0.9*TEX(tex5,v_uv.xy*0.4+v_col.rg).r-0.3;
#endif
o_col=float4(v_col.rgb,saturate(v_col.a*a));
