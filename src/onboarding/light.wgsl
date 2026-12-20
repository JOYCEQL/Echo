// Blue and amber beams converge above the rising mark. All geometry is relative to the window.
struct Light {
    rect: vec4f,
    clip: vec4f,
    fade: vec4u,
    surface: vec4f,
    motion: vec4f, // flow, opening time, reveal, opacity
}
@group(0) @binding(0) var<uniform> light: Light;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = array<vec2f,3>(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.));
    return vec4f(p[i],0.,1.);
}


fn hash2(x:vec2f) -> f32 {
    let p = fract(x.xyx * vec3f(0.1031,0.103,0.0973));
    let q = p + dot(p,p.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(uv:vec2f) -> f32 {
    let p = floor(uv);
    let delta = fract(uv);
    let f = delta * delta * (3. - 2. * delta);
    return mix(mix(hash2(p), hash2(p + vec2f(1.,0.)), f.x),
               mix(hash2(p + vec2f(0.,1.)), hash2(p + 1.), f.x), f.y);
}

fn band(x:f32, left:f32, right:f32, w:f32, feather:f32) -> f32 {
    return smoothstep(left-w,left+w,x) * (1.-smoothstep(right-feather,right+feather,x));
}

fn bell(x:f32) -> f32 { return exp(-x*x); }

@fragment fn fs(@builtin(position) pos:vec4f) -> @location(0) vec4f {
    let pixel = pos.xy + light.surface.xy;
    let s = (pixel-light.rect.xy)/light.rect.zw;
    let ratio = light.rect.z/light.rect.w;
    let t = light.motion.x;
    let intro = light.motion.y;
    let closed = smoothstep(0.24,2.05,intro);
    let rise = smoothstep(0.6,1.3,intro)*(1.-smoothstep(1.5,2.62,intro));
    let settle = smoothstep(3.86,5.02,intro);
    let spread = light.motion.z;

    // Warped angular coordinates keep the fine streaks aligned with the wider rays.
    let p = (s-vec2f(.5,0.))*vec2f(mix(ratio,1.55,.42),1);
    let y = p.y;
    let f = t*.59;
    let b = .5+.5*sin(1.68*f+.7);
    let seed = hash2(pixel);
    let n = noise(p*vec2f(38.,23.)-vec2f(.18*f,.32*f))-.5;
    let warp = (noise(p*vec2f(7.,5.)+vec2f(f*.2,-f*.126))-.5)*.015+n*.004;
    let level = mix(.12,.17,closed)+.014*sin(f);
    let o = vec2f(-.13*(1.-closed)+.047*sin(f*.85)+.027*cos(f*1.3),-level);
    let v = p-o;
    let r = length(v);
    let a = atan2(v.x,v.y);
    var u = a*(.9+.125*closed-.075*spread)+.025*sin(7.*r-1.19*f)+.055*sin(f+1.7*a+.7*r)+.033*cos(5.*a+.82*f+r)+warp;
    u+=.102*(1.-closed)*sin(1.6*r+2.3*t)-.04*r*r;
    let sweep = .066*sin(.9*f-.7*r);
    let silk = noise(vec2f(a*90.+5.*sin(f*.36),r*3.2-f*.48));
    let streak = noise(vec2f(u*27.+f*.67,r*.84-f*.46));
    let haze = noise(vec2f(u*8.+.48*f,1.9*r-.31*f));
    let bright = clamp(.27*streak+.43*haze+.12*silk+.18*b,0.,1.);
    let glow = bell((a-.035)*1.32)*exp(-y*1.37);

    // Mix the reflected light and the sharp warm bands.
    var blue = mix(vec3f(.001,.195,.65),vec3f(.01,.54,1.),bright);
    blue+=vec3f(.005,.015,.095)*sin(3.*a+f*.71);
    let air = mix(blue,vec3f(.47,.402,.705),clamp(glow*.84+(.085+.14*bright)*cos(u*10.+sweep*8.),0.,1.));
    let w = .0035+warp*.05;
    let m = u+.036*sin(r*2.+.92*f);
    let core = band(m,-.05-sweep*.25,.31+.28*sweep,w,.026);
    let wingL = band(u,-1.21+sweep,-1.044+.57*sweep,.012,w);
    let wingR = band(u,.892-.34*sweep,1.027+sweep*.3,w,.014);
    let side = band(u,-.667+.04*sin(f+.6),-.342+.36*sweep,w,.018);
    let slit = band(u,-.545+sweep*.46,-.414+sweep*.58,.014,w);
    let east = band(u,.48-.28*sweep,.609+.43*sweep,.028,w);
    let line = band(m,.117+sweep*.6,.134+sweep*.6,w,w);
    let amber = clamp(.89*core+.88*wingL+.95*wingR+.83*side+.64*east,0.,1.);
    let bounce = bell((u+.44)*5.)+bell((u-.36)*4.9)+.87*bell((u+.98)*4.2)+bell((u-.95)*5.05);
    let red = clamp(.18*bounce+.25*glow+.084*bright+.072*streak-.12*y,0.,.82);
    var c = mix(air,vec3f(1.,.423,.375),red);
    let apricot = mix(vec3f(1.,.428,.196),vec3f(1.,.746,.442),.69*glow+.18*bright+.06);
    c=mix(c,apricot,amber*(.96+.04*bright));
    c=mix(c,vec3f(1.,.846,.56),(.68*slit+.86*line+core*.14)*(.81+.19*glow));
    c=mix(c,vec3f(1.,.718,.414),.77*bell(v.x*2.6)*exp(-3.8*y));
    c+=vec3f(.23,.23,.245)*bell(v.x*4.)*exp(-8.25*y);
    c+=vec3f(.8,.9,1.)*(silk-.5)*.032+vec3f(.035,.06,.08)*(streak-.5);

    // Darken behind the controls and open the light again on entry.
    let depth = closed*(1.-.12*settle)*(1.-spread);

    let midShade = smoothstep(-.05,.50,y+.07*cos(5.1*p.x));
    var dark = mix(.245,.93,midShade);
    dark*=1.-.88*exp(-9.1*y);
    dark+=.05*smoothstep(.73,1.,y);
    let ink = mix(vec3f(.001,.036,.115),vec3f(.028,.015,.039),smoothstep(.44,1.,y));
    var night = mix(c,ink,dark);
    night*=1.-.34*smoothstep(.56,1.,y);
    night+=vec3f(0.,.019,.056)*bell(p.x*2.6)*bell((y-.53)*5.);
    c=mix(c,night,depth);
    c+=vec3f(.52,.233,.066)*rise*bell(p.x*2.45)*bell((1.035-y)*3.1);
    c+=vec3f(.12,.051,.038)*settle*(1.-spread)*bell(p.x*2.3)*bell((1.04-y)*4.4);
    c=mix(c,vec3f(1.,.872,.728),.46*spread*bell(v.x*1.6)*bell((y-.3)*1.74));
    c += vec3f((seed-.5)*mix(.028,.018,depth)+.012*n);
    let color = clamp(c,vec3f(0.),vec3f(1.));
    let alpha = clip_alpha(pixel,light.clip,light.fade)*light.motion.w;
    let linear = select(pow((color+0.055)/1.055,vec3f(2.4)),color/12.92,color<vec3f(0.04045));
    return vec4f(select(linear,color,light.surface.z>0.)*alpha,alpha);
}
