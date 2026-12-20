struct Panel { center: vec4f, halfsize: vec4f, pose:vec4f }
struct Scene {
 eye: vec4f, right: vec4f, up: vec4f, forward: vec4f,
 options: vec4f, finishes: array<vec4f,8>, panels: array<Panel,256>, lines:array<vec4f,48>
}
@group(0) @binding(0) var<uniform> s: Scene;
// One header per solid (first, end, outward normal YZ), then local XYZ and radius.
@group(0) @binding(1) var<storage, read> hardware: array<vec4f>;
struct Vertex { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i:u32)->Vertex {
 let p=vec2f(f32((i<<1u)&2u),f32(i&2u))*2.-1.;
 return Vertex(vec4f(p,0.,1.),p);
}
struct Hit { t:f32, id:i32, normal:vec3f, edge:f32 }
fn rotate(v:vec3f,cs:vec2f)->vec3f{
 return vec3f(cs.x*v.x+cs.y*v.z,v.y,cs.x*v.z-cs.y*v.x);
}
// The pin shares the fixed leaf's transform and selection ID. Solve the radial
// chord in XZ and clip the near end to the two circular caps.
fn cylinder(o:vec3f,d:vec3f,id:i32,radius:f32,half_height:f32,pin:bool)->Hit{
 var miss=Hit(100.,-1,vec3f(0.),0.);

 let len2=dot(d.xz,d.xz);
 var t=0.;
 if(len2>1e-10){
  let nearest=-dot(o.xz,d.xz)/len2;
  let axis=o.xz+nearest*d.xz;
  let r2=radius*radius-dot(axis,axis);
  if(r2<0.){return miss;}
  t=nearest-sqrt(r2/len2);
  let p=o+t*d;
  if(t>0. && abs(p.y)<half_height){
   let band=select(1.,abs(abs(p.y)-0.005),pin);
   return Hit(t,id,normalize(vec3f(p.x,0.,p.z)),min(band,half_height-abs(p.y)));
  }
 }
 if(abs(d.y)>1e-7){
  t=(-sign(d.y)*half_height-o.y)/d.y;
  let r=length(o.xz+d.xz*t);
  if(t>0. && r<=radius){return Hit(t,id,vec3f(0.,-sign(d.y),0.),radius-r);}
 }
 return miss;
}
// Slab intersection. Ignore the previous solid for transparent surfaces.
fn trace(o:vec3f,d:vec3f,skip:i32,shadow:bool)->Hit{
 var hit=Hit(100.,-1,vec3f(0.),0.);

 for(var i=0;i<i32(s.right.w);i++){
  let b=s.panels[i];
  if(i==skip || (shadow && b.halfsize.w<0.)){continue;}
  if(abs(b.pose.w)==2.){
   let pin=cylinder(o-b.center.xyz-vec3f(0.006*sign(b.pose.w),0.,0.),d,i,0.00245,0.0155,true);
   if(pin.t<hit.t){hit=pin;if(shadow){break;}}
  }
  let cs=vec2f(b.pose.x,-b.pose.y);
  let ray=rotate(d,cs);
  let rel=rotate(b.center.xyz-o,cs);
  if(b.pose.w>=6.){
   let knob=cylinder(-rel.xzy,ray.xzy,i,b.halfsize.x,b.halfsize.z,false);
   if(knob.t<hit.t){
    hit=Hit(knob.t,i,rotate(knob.normal.xzy,b.pose.xy),knob.edge);
    if(shadow){break;}
   }
   continue;
  }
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
// Flush countersunk head. A dark seat and rolled rim surround brushed steel.
// The faceted cross recess is shaded in the same tangent frame as the plate.
fn fasteners(id:i32,c:vec3f,n:vec3f,d:vec3f,t:f32,color:vec3f)->vec3f {
 let range=hardware[id];
 if(range.x==range.y || dot(range.zw,n.yz)<0.99){return color;}
 let depth=select(t,s.eye.w,s.eye.w>0.);
 let pixel=depth*s.options.z;
 let incidence=max(0.1,abs(dot(n,d)));
 for(var i=i32(range.x); i<i32(range.y); i++){
  let head=hardware[i];
  let delta=c-head.xyz;
  if(abs(delta.x)>head.w+pixel){continue;}
  let uv=select(delta.xy,delta.xz,abs(n.y)>0.5)/head.w;
  let r=length(uv);
  let aa=clamp(pixel/(head.w*sqrt(incidence))*0.58,0.008,0.85);
  if(r>1.08+aa){continue;}
  let cover=1.-smoothstep(1.-aa,1.+aa,r);
  let phi=fract(sin(dot(head.xy+head.zz+vec2f(f32(id)*0.012,0.),vec2f(123.4,837.2)))*389.3)*1.57;
  let rot=vec2f(cos(phi),sin(phi));
  let p=vec2f(dot(uv,rot),dot(uv,vec2f(-rot.y,rot.x)));
  let a=abs(p);
  let cross_dist=max(min(a.x,a.y)-0.115,max(a.x,a.y)-0.55);
  let drive=1.-smoothstep(-aa,aa,cross_dist);
  let radial=uv/max(r,0.001);
  let bevel=smoothstep(0.69-aa,0.88+aa,r);
  let seat=smoothstep(0.86-aa,0.97+aa,r);
  let brush=0.035*sin(r*155.)*(1.-smoothstep(0.01,0.06,aa));
  let glint=dot(radial,normalize(vec2f(-0.45,0.84)+d.xy*0.25));
  let streak=pow(max(0.,1.-abs(p.x*0.63+p.y*0.76+0.15)),4.);
  var steel=vec3f(0.57,0.62,0.68)*(0.34+0.53*streak+brush+0.17*incidence);
  steel=mix(steel,vec3f(0.08+0.97*pow(abs(glint),7.)),bevel);
  steel=mix(steel,vec3f(0.022,0.019,0.018),seat);
  let wall=smoothstep(-0.10-aa,0.0,cross_dist)*max(0.,dot(p,vec2f(-1.,1.)));
  steel=mix(steel,vec3f(0.009+0.24*wall),drive);
  if(s.up.w>0.5){steel=mix(color,vec3f(0.045),max(drive,seat));}
  return mix(color,steel,cover);
 }
 return color;
}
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
 let woodgrain=0.93+0.07*sin(630.*rings+sin(93.*rings)*4.)+0.035*sin(1600.*rings+q.x*9.);
 let finish=s.finishes[i32(abs(b.center.w))-1];
 let pattern=i32(finish.w);
 let rough=fract(finish.w);
 var grain=woodgrain;
 if(pattern==1){grain=1.;}
 if(pattern==2){
  let weave=sin(q.x*3100.)*sin(q.y*3050.)+sin(q.y*1771.);
  grain=0.95+0.05*weave+0.025*sin(q.x*980.);
 }
 if(pattern==3){
  let vein=abs(sin(14.*q.x+21.*q.y+sin(q.y*35.)+0.45*sin(q.x*46.+sin(q.y*95.))));
  grain=0.92+0.08*woodgrain-0.28*(1.-smoothstep(0.,0.09,vein));
 }
 var base=mix(finish.rgb*grain,vec3f(0.09,0.60,0.52),max(0.,b.halfsize.w)*0.52);
 let brass=abs(b.pose.w)>0.5;
 var metal=select(0.,1.,brass);
 let pin=abs(b.pose.w)==2. && length(c.xz-vec2f(0.006*sign(b.pose.w),0.))<0.00246;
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
 if(b.pose.w>=3.){
  let finish=i32(b.pose.w)%3;
  if(finish==1){base=vec3f(0.68,0.72,0.77);}
  if(finish==2){base=vec3f(0.024,0.028,0.034);metal=0.24;}
  let refl=reflect(d,n);
  base*=0.78+0.38*smoothstep(-0.2,0.5,refl.y)+0.4*pow(max(0.,refl.x),6.);
 }
 var edge=1.-smoothstep(0.0005,0.0025,h.edge);
 if(brass){
  edge=1.-smoothstep(0.00008,0.00055,h.edge);
  // Fine brushed highlights break up the reflection on machined surfaces.
  let grain_coord=c.y+0.00004*sin(560.*c.x);
  base*=0.95+0.021*sin(28740.*grain_coord+2.1*sin(grain_coord*4710.))+0.012*sin(51330.*grain_coord);
 }
 if(pin){
  base*=0.41+0.63*max(0.,dot(n,normalize(vec3f(-0.45,0.1,1.))));
  base+=vec3f(0.55)*pow(max(0.,dot(n,normalize(vec3f(0.42,0.,1.)))),25.);
  base*=1.-edge*0.84;
 }

 // Dielectric GGX, Schlick Fresnel, Smith masking and hemispherical fill.
 let l=max(0.,dot(n,light));
 let v=max(0.001,dot(n,-d));
 let m=normalize(light-d);
 let a2=pow(rough,4.);
 let den=1.+pow(max(0.,dot(n,m)),2.)*(a2-1.);
 let f=mix(0.04,0.48,metal)+mix(0.96,0.52,metal)*pow(1.-clamp(dot(m,-d),0.,1.),5.);
 let k=pow(rough+1.,2.)/8.;
 let spec=f*a2/(4.*den*den*mix(v,1.,k)*mix(l,1.,k));
 var direct=l;
 if(l>0. && trace(p+n*0.0001,light,h.id,true).id>=0){direct=0.;}
 let bounce=trace(p+n*0.00015,normalize(n+vec3f(0.35,0.68,0.9)),h.id,false);
 let ambient=0.56+0.44*smoothstep(0.,0.55,bounce.t);
 let fill=ambient*mix(vec3f(0.28,0.25,0.23),vec3f(0.66,0.72,0.81),n.y*0.5+0.5);
 var color=(metal*base*0.20+fill*base+direct*(0.96*base+spec)*0.8)*(1.-edge*0.34);
 if(s.up.w>0.5){color=mix(bg,select(vec3f(0.035),vec3f(0.,0.46,0.36),b.halfsize.w>0.),edge);}
 if(pin){return color;}
 return fasteners(h.id,c,rotate(n,cs),rotate(d,cs),h.t,color);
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