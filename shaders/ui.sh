//#vary
float4 v_uv;
float4 v_col;
//#common
//#vs
o_pos=float4(a_pos.x*vc[0].x-1.0,1.0-a_pos.y*vc[0].y,0.0,1.0);
v_uv=float4(a_uv,a_nrm.x,a_nrm.y); v_col=a_col;
//#ps
#if defined(IMAGE)
float4 t=TEX(tex0,v_uv.xy);
o_col=float4(t.rgb*v_col.rgb,v_uv.z>0.5?t.a*v_col.a:v_col.a);
#else
o_col=float4(v_col.rgb,v_col.a*TEX(tex0,v_uv.xy).r);
#endif
