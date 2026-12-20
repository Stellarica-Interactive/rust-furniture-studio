struct Panel { center: vec4f, halfsize: vec4f, pose:vec4f }
struct Scene {
 eye: vec4f, right: vec4f, up: vec4f, forward: vec4f,
 wood: vec4f, options: vec4f, panels: array<Panel,48>, lines:array<vec4f,48>
}
@group(0) @binding(0) var<uniform> s: Scene;
struct Vertex { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i:u32)->Vertex {
 let p=vec2f(f32((i<<1u)&2u),f32(i&2u))*2.-1.;
 return Vertex(vec4f(p,0.,1.),p);
}
struct Hit { t:f32, id:i32, normal:vec3f, edge:f32 }
fn rotate(v:vec3f,cs:vec2f)->vec3f{
 return vec3f(cs.x*v.x+cs.y*v.z,v.y,cs.x*v.z-cs.y*v.x);
}
// Slab intersection. Ignore the previous solid for transparent surfaces.
fn trace(o:vec3f,d:vec3f,skip:i32,shadow:bool)->Hit{
 var hit=Hit(100.,-1,vec3f(0.),0.);

 for(var i=0;i<i32(s.right.w);i++){
  let b=s.panels[i];
  if(i==skip || (shadow && b.halfsize.w<0.)){continue;}
  let cs=vec2f(b.pose.x,-b.pose.y);
  let ray=rotate(d,cs);
  let rel=rotate(b.center.xyz-o,cs);
  let inv=1./select(ray,vec3f(1e-7),abs(ray)<vec3f(1e-7));
  let v=rel*inv;
  let r=b.halfsize.xyz*abs(inv);
  let a=v-r;
  let z=v+r;
  let t=max(max(a.x,a.y),a.z);
  if(t>0. && t<hit.t && t<=min(min(z.x,z.y),z.z)){
   let n=select(select(vec3f(0.,0.,1.),vec3f(0.,1.,0.),t==a.y),vec3f(1.,0.,0.),t==a.x);
   let dist=b.halfsize.xyz-abs(ray*t-rel)+n;
   hit=Hit(t,i,rotate(-sign(ray)*n,b.pose.xy),min(min(dist.x,dist.y),dist.z));
   if(shadow){break;}
  }
 }
 return hit;
}
const light=vec3f(-0.436436,0.872872,0.218218);
fn shade(o:vec3f,d:vec3f,h:Hit)->vec3f{
 let bg=vec3f(0.82,0.85,0.86)-0.07*d.y;
 if(h.id<0){
  let t=(s.forward.w-o.y)/min(-0.00001,d.y);
  if(t>0. && d.y<0. && t<20. && s.up.w<0.5){
   let p=o+t*d;
   if(trace(p,light,-1,true).id>=0){return bg*0.72;}
  }
  return bg;
 }
 let b=s.panels[h.id];
 let p=o+h.t*d;
 let n=h.normal;
 let cs=vec2f(b.pose.x,-b.pose.y);
 let c=rotate(p-b.center.xyz,cs);
 let q=select(c,c.yxz,b.center.w>0.);
 let rings=length(q.yz+vec2f(0.19,0.23)+0.006*sin(q.x*8.));
 let grain=0.93+0.07*sin(630.*rings+sin(93.*rings)*4.)+0.035*sin(1600.*rings+q.x*9.);
 var base=mix(s.wood.rgb*grain,vec3f(0.09,0.60,0.52),max(0.,b.halfsize.w)*0.52);
 var metal=b.pose.w;
 if(b.pose.z>0. && rotate(n,cs).z>0.99 && s.options.y>0.){
  let size=2.*b.halfsize.xy;
  let uv=c.xy+b.halfsize.xy;
  var dist=1.;
  for(var i=0;i<i32(s.options.y);i++){
   let line=s.lines[i];
   let ab=(line.zw-line.xy)*size;
   let ap=uv-line.xy*size;
   dist=min(dist,length(ap-ab*clamp(dot(ap,ab)/dot(ab,ab),0.,1.)));
  }
  let aa=clamp(h.t*0.00055,0.00035,0.0025);
  base=mix(vec3f(0.038,0.019,0.009),base,smoothstep(0.0028-aa,0.0028+aa,dist));
  metal=1.-smoothstep(0.0015-aa,0.0015+aa,dist);
 }
 base=mix(base,vec3f(1.,0.59,0.13),metal);
 let edge=1.-smoothstep(0.0005,0.0025,h.edge);
 if(s.up.w>0.5){return mix(bg,select(vec3f(0.035),vec3f(0.,0.46,0.36),b.halfsize.w>0.),edge);}
 // Dielectric GGX, Schlick Fresnel, Smith masking and hemispherical fill.
 let l=max(0.,dot(n,light));
 let v=max(0.001,dot(n,-d));
 let m=normalize(light-d);
 let a2=pow(s.wood.w,4.);
 let den=1.+pow(max(0.,dot(n,m)),2.)*(a2-1.);
 let f=mix(0.04,0.48,metal)+mix(0.96,0.52,metal)*pow(1.-clamp(dot(m,-d),0.,1.),5.);
 let k=pow(s.wood.w+1.,2.)/8.;
 let spec=f*a2/(4.*den*den*mix(v,1.,k)*mix(l,1.,k));
 var direct=l;
 if(l>0. && trace(p+n*0.0001,light,h.id,true).id>=0){direct=0.;}
 let fill=mix(vec3f(0.28,0.25,0.23),vec3f(0.66,0.72,0.81),n.y*0.5+0.5);
 return (metal*base*0.20+fill*base+direct*(0.96*base+spec)*0.8)*(1.-edge*0.34);
}
@fragment fn fs(v:Vertex)->@location(0) vec4f{
 let delta=v.uv.x*s.right.xyz+v.uv.y*s.up.xyz;
 let o=s.eye.xyz+delta*s.eye.w;
 let d=normalize(s.forward.xyz+select(delta,vec3f(0.),s.eye.w>0.));
 let h=trace(o,d,-1,false);
 var color=shade(o,d,h);
 if(h.id>=0 && s.panels[h.id].halfsize.w<0.){
  color=mix(shade(o,d,trace(o,d,h.id,false)),color,0.31);
 }
 if(s.options.x<0.5){color=pow(max(color,vec3f(0.)),vec3f(1./2.2));}
 return vec4f(color,1.);
}
