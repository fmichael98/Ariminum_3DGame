// The surfaces of the city, whose pictures are not seen to come back.
//
// The same as `assets/shaders/trama.wesl` in the game for Windows, in the language of the browser: who changes one
// changes the other. Every point takes its piece of picture from a place that only depends on where it is. How, says the
// rule of the map (crates/map/data/ripetizioni.json), that arrives in the sheet of the city already as numbers. Here
// surfaces have a colour and no relief: one or two looks at the picture for each point.

import { type MeshLambertMaterial, Vector4 } from "three"

export interface Woven {
  kind: "still" | "free" | "courses" | "tiles"
  tone: [number, number, number, number]
  dirt: [number, number, number, number]
  way: [number, number, number, number]
  list: [number, number, number]
  numbers: number[]
}

/** Most numbers a surface has, by four: see `MOST_NUMBERS`. */
const FOURS = 64

const COMMON = /* glsl */ `
  uniform vec4 weaveTone;
  uniform vec4 weaveDirt;
  uniform vec4 weaveWay;
  uniform vec4 weaveList;
  uniform vec4 weaveNumbers[ ${FOURS} ];
  varying vec3 vPlace;

  const int UNEVEN = 1, ONE = 2, FIXED = 4, SHUFFLED = 8, UPRIGHT = 16, TURNS = 32, LEVELLED = 64;
  bool has( int bit ) { return ( int( weaveList.z ) & bit ) != 0; }
  float number( int at ) { return weaveNumbers[ at >> 2 ][ at & 3 ]; }

  float chance( vec2 at ) {
    vec3 p = fract( at.xyx * 0.1031 );
    p += dot( p, p.yzx + 33.33 );
    return fract( ( p.x + p.y ) * p.z );
  }
  vec4 chances( vec4 x, vec4 y, float z ) {
    vec4 a = fract( x * 0.1031 ), b = fract( y * 0.1031 ), c = vec4( fract( z * 0.1031 ) );
    vec4 d = a * ( c + 31.32 ) + b * ( b + 31.32 ) + c * ( a + 31.32 );
    a += d; b += d; c += d;
    return fract( ( a + b ) * c );
  }
  // Patches about as large as one, in every direction: 0 to 1, half in the middle.
  float spots( vec3 at ) {
    vec3 i = floor( at ), f = at - i;
    f = f * f * ( 3.0 - 2.0 * f );
    vec4 x = vec4( i.x, i.x + 1.0, i.x, i.x + 1.0 ), y = vec4( i.y, i.y, i.y + 1.0, i.y + 1.0 );
    vec4 corners = mix( chances( x, y, i.z ), chances( x, y, i.z + 1.0 ), f.z );
    vec2 sides = mix( corners.xy, corners.zw, f.y );
    return ( mix( sides.x, sides.y, f.x ) - 0.5 ) * 1.16 + 0.5;
  }

  // From where a point takes its piece of picture: one place or, while one fades into the other, two.
  struct Look { vec2 here; vec2 there; float part; vec4 turned; float own; };

  vec2 turn( vec2 at, vec2 by ) { return vec2( by.x * at.x - by.y * at.y, by.y * at.x + by.x * at.y ); }

  // Where the place jumps from a point to the next the picture is read with the slopes of the coordinates as they were,
  // or blurred lines would appear along the cuts; everywhere else in the usual way, crisper on what is seen askew.
  vec3 lookUp( Look look, vec2 uv ) {
    vec2 x = dFdx( uv ), y = dFdy( uv ), moved = look.here - uv;
    bool jumps = false;
    if ( CUTS ) {
      vec2 leap = abs( dFdx( moved ) ) + abs( dFdy( moved ) );
      // the card works on squares of four points: if one sees the jump, the other three must know it
      float seen = step( 0.001 + 0.25 * max( length( x ), length( y ) ), max( leap.x, leap.y ) );
      seen += fwidth( seen );
      seen += fwidth( seen );
      jumps = seen > 0.0;
    }
    vec3 seen = vec3( 0.0 );
    if ( look.part < 1.0 ) seen = jumps ? textureGrad( map, look.here, x, y ).rgb : texture2D( map, look.here ).rgb;
    if ( look.part > 0.0 ) {
      vec3 other = CUTS ? textureGrad( map, look.there, x, y ).rgb : texture2D( map, look.there ).rgb;
      seen = look.part < 1.0 ? mix( seen, other, look.part ) : other;
    }
    return seen;
  }

  // Of an arc of stones the sides, where the joints are thicker, are darker than the middle: from afar a street would be
  // all stripes. The colour of each column is brought to that of the whole, and then the whole is all one sees.
  vec3 levelled( vec3 seen, vec2 uv, float wide ) {
    float away = smoothstep( 0.012, 0.04, wide );
    if ( away <= 0.0 ) return seen;
    float last = log2( float( textureSize( map, 0 ).x ) );
    vec3 all = textureLod( map, vec2( 0.5 ), last ).rgb, column = vec3( 0.0 );
    for ( int i = 0; i < 4; i ++ ) column += 0.25 * textureLod( map, vec2( uv.x, 0.125 + 0.25 * float( i ) ), max( last - 4.0, 0.0 ) ).rgb;
    return mix( seen * mix( vec3( 1.0 ), all / max( column, vec3( 0.01 ) ), away ), all, smoothstep( 0.04, 0.12, wide ) );
  }

  // How much is left of patches so many to a metre, when a point of the screen is this wide.
  float remains( float many, float wide ) { return 1.0 - smoothstep( 0.25, 0.6, many * wide ); }

  // A slow change of tone, and what the years have left.
  vec3 strewn( vec3 place ) {
    bool less = weaveList.w > 0.5;
    vec3 p = place / weaveTone.w;
    float tone = 1.0 + 2.0 * weaveTone.x * ( 0.62 * spots( p * 0.29 + 3.1 ) + 0.38 * spots( p * 0.97 - 8.7 ) - 0.5 );
    if ( weaveTone.y > 0.0 ) {
      float broad = 0.45 * spots( place / 23.0 + 61.0 ) + 0.35 * spots( place / 11.0 - 27.0 ) + 0.2 * spots( place / 5.5 + 13.0 );
      tone *= 1.0 + 3.2 * weaveTone.y * ( broad - 0.5 );
    }
    float wide = max( length( dFdx( place ) ), length( dFdy( place ) ) );
    if ( weaveTone.z <= 0.0 ) return vec3( tone );
    float third = 0.5;
    if ( !less && remains( 4.9, wide ) > 0.0 ) third = mix( 0.5, spots( place * 4.9 + 7.9 ), remains( 4.9, wide ) );
    float halo = 0.5 * spots( place * 0.55 + 41.7 ) + 0.3 * spots( place * 1.7 - 12.3 ) + 0.2 * third;
    float spot = 0.5, spotted = 0.278;
    if ( remains( 2.3, wide ) > 0.0 ) {
      float small = 0.5;
      if ( remains( 7.3, wide ) > 0.0 ) small = mix( 0.5, spots( place * 7.3 - 31.0 ), remains( 7.3, wide ) );
      spot = 0.55 * spots( place * 2.3 + 5.5 ) + 0.45 * small;
      spotted = mix( 0.278, smoothstep( 0.46, 0.74, spot ), remains( 2.3, wide ) );
    }
    float pores = 0.265;
    if ( !less && remains( 15.0, wide ) > 0.0 ) {
      float fine = 0.55 * spots( place * 15.0 + 2.2 ) + 0.45 * spots( place * 37.0 - 6.6 );
      pores = mix( 0.265, smoothstep( 0.44, 0.78, fine ), remains( 15.0, wide ) );
    }
    float dirt = 0.42 * smoothstep( 0.34, 0.72, halo ) + 0.5 * spotted + 0.55 * pores * ( 0.35 + spot );
    if ( weaveDirt.w > 0.0 ) {
      float streaks = 0.208;
      if ( !less && remains( 9.0, wide ) > 0.0 ) {
        float run = 0.6 * spots( place * vec3( 9.0, 0.55, 9.0 ) + 3.3 ) + 0.4 * spots( place * vec3( 1.3, 0.35, 1.3 ) - 9.1 );
        streaks = mix( 0.208, smoothstep( 0.5, 0.78, run ), remains( 9.0, wide ) );
      }
      dirt = 0.9 * dirt + 0.34 * streaks;
    }
    return tone * mix( vec3( 1.07 ), weaveDirt.rgb, weaveTone.z * min( dirt, 1.15 ) );
  }
`

const CHOOSE: Record<Woven["kind"], string> = {
  still: /* glsl */ `
  Look choose( vec2 uv, vec3 place ) { return Look( uv, uv, 0.0, vec4( 1.0, 0.0, 1.0, 0.0 ), 1.0 ); }`,
  free: /* glsl */ `
  vec2 quarter( float layer ) {
    float q = floor( chance( vec2( layer, 23.0 ) ) * 4.0 );
    return ( int( q ) & 1 ) == 1 ? vec2( 0.0, 2.0 - q ) : vec2( 1.0 - q, 0.0 );
  }
  // Wide patches divide the surface in layers. The even ones are read here, the odd ones there: each changes place only
  // while the other is seen.
  Look choose( vec2 uv, vec3 place ) {
    float at = spots( place * weaveWay.x / weaveTone.w + 17.3 ) * 16.0;
    float layer = floor( at );
    float even = 2.0 * floor( layer * 0.5 + 0.5 ), odd = 2.0 * floor( layer * 0.5 ) + 1.0;
    Look look;
    look.turned = has( TURNS ) ? vec4( quarter( even ), quarter( odd ) ) : vec4( 1.0, 0.0, 1.0, 0.0 );
    look.here = turn( uv, look.turned.xy ) + vec2( chance( vec2( even, 3.0 ) ), chance( vec2( even, 9.0 ) ) );
    look.there = turn( uv, look.turned.zw ) + vec2( chance( vec2( odd, 3.0 ) ), chance( vec2( odd, 9.0 ) ) );
    float halfWay = weaveList.w > 0.5 ? 0.07 : 0.2;
    look.part = smoothstep( 0.5 - halfWay, 0.5 + halfWay, at - layer );
    if ( even > layer ) look.part = 1.0 - look.part;
    look.own = 1.0;
    return look;
  }`,
  courses: /* glsl */ `
  // Where a stretch of a course takes its stones: \`row\` is its course in the whole city, \`course\` in the picture.
  vec2 taken( vec2 at, float row, int course, float rest, float stretch, float begins ) {
    float a = chance( vec2( row * 1.37 + 5.0, stretch ) ), b = chance( vec2( stretch + 31.0, row ) );
    int count = int( weaveWay.x ), source = course, joints = 0;
    float y = at.y;
    if ( has( UNEVEN ) ) {
      joints = 2 * count;
      if ( has( SHUFFLED ) ) {
        int alike = int( weaveList.x );
        source = int( number( 2 * count + course * alike + int( b * float( alike ) * 0.9999 ) ) + 0.5 );
        joints += count * alike;
      }
      y = number( source ) + ( rest - number( course ) ) * number( count + source ) / number( count + course );
    } else if ( has( SHUFFLED ) ) {
      int down = int( b * weaveWay.x * 0.9999 );
      source = ( course + down ) % count;
      y += float( down ) / weaveWay.x;
    }
    float x = at.x + a;
    int each = int( weaveList.y );
    if ( each > 0 ) x = number( joints + source * each + int( a * float( each ) * 0.9999 ) ) + at.x - begins;
    return has( UPRIGHT ) ? vec2( y, x ) : vec2( x, y );
  }
  // Every course slides on its own and changes every metre or two: the cut falls in a joint, or fades in a finger.
  Look choose( vec2 uv, vec3 place ) {
    vec2 at = has( UPRIGHT ) ? uv.yx : uv;
    float count = weaveWay.x, rest = 0.0, row = 0.0;
    int course = 0;
    if ( has( UNEVEN ) ) {
      float whole = floor( at.y - number( 0 ) );
      rest = at.y - whole;
      for ( int i = 1; i < int( count ); i ++ ) if ( rest >= number( i ) ) course = i;
      row = whole * count + float( course );
    } else if ( ! has( ONE ) ) {
      row = floor( ( at.y - weaveWay.y ) * count );
      course = int( row - count * floor( row / count ) ) % int( count );
    }
    float every = weaveWay.z;
    float begins = has( FIXED ) ? number( course * int( weaveList.y ) ) : chance( vec2( row, 71.0 ) ) * every;
    float along = ( at.x - begins ) / every, stretch = floor( along );
    Look look;
    look.here = look.there = taken( at, row, course, rest, stretch, begins + stretch * every );
    look.part = 0.0;
    look.turned = vec4( 1.0, 0.0, 1.0, 0.0 );
    look.own = 1.0;
    if ( weaveWay.w > 0.0 ) {
      look.part = clamp( ( along - stretch - 1.0 ) * every / weaveWay.w + 1.0, 0.0, 1.0 );
      if ( look.part > 0.0 ) look.there = taken( at, row, course, rest, stretch + 1.0, 0.0 );
    }
    return look;
  }`,
  tiles: /* glsl */ `
  float joint( float column, float line ) { return line + 0.1 * ( chance( vec2( column, line ) ) - 0.5 ); }
  // Each tile of the roof is one of the sixty-six of the picture, taken whole with its edges.
  Look choose( vec2 uv, vec3 place ) {
    float x = ( uv.x - number( 0 ) ) * 11.0, y = ( uv.y - number( 12 ) ) * 6.0;
    float column = floor( x ), line = floor( y + 0.5 );
    if ( y < joint( column, line ) ) line -= 1.0;
    float above = joint( column, line ), below = joint( column, line + 1.0 );
    int which = int( chance( vec2( line * 1.37 + 5.0, column ) ) * 65.99 );
    int c = which % 11, first = 12 + which;
    Look look;
    look.here = look.there = vec2(
      mix( number( c ), number( c + 1 ), x - column ),
      mix( number( first ), number( first + 11 ), ( y - above ) / ( below - above ) ) );
    look.part = 0.0;
    look.turned = vec4( 1.0, 0.0, 1.0, 0.0 );
    float small = max( length( dFdx( uv ) ), length( dFdy( uv ) ) ) * 11.0;
    look.own = 1.0 + 2.0 * weaveWay.x * ( 1.0 - smoothstep( 0.35, 1.0, small ) ) * ( chance( vec2( column, line * 1.7 ) ) - 0.5 );
    return look;
  }`,
}

/** Keeps the picture of a material from being seen to come back; `light` to do with less. */
export function weave(material: MeshLambertMaterial, woven: Woven, light: boolean) {
  const { kind, tone, dirt, way, list, numbers } = woven
  const fours = Array.from({ length: FOURS }, (_, at) => {
    const [x = 0, y = 0, z = 0, w = 0] = numbers.slice(at * 4, at * 4 + 4)
    return new Vector4(x, y, z, w)
  })
  const uniforms = {
    weaveTone: { value: new Vector4(...tone) },
    weaveDirt: { value: new Vector4(...dirt) },
    weaveWay: { value: new Vector4(...way) },
    weaveList: { value: new Vector4(...list, light ? 1 : 0) },
    weaveNumbers: { value: fours },
  }
  material.onBeforeCompile = (program) => {
    Object.assign(program.uniforms, uniforms)
    program.vertexShader = program.vertexShader
      .replace("void main() {", "varying vec3 vPlace;\nvoid main() {")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\n\tvPlace = ( modelMatrix * vec4( position, 1.0 ) ).xyz;")
    program.fragmentShader = program.fragmentShader
      .replace("void main() {", `#ifdef USE_MAP\n#define CUTS ${kind === "courses" || kind === "tiles"}\n${COMMON}\n${CHOOSE[kind]}\n#endif\nvoid main() {`)
      .replace(
        "#include <map_fragment>",
        `#ifdef USE_MAP
          Look look = choose( vMapUv, vPlace );
          vec3 seen = lookUp( look, vMapUv );
          if ( has( LEVELLED ) ) seen = levelled( seen, vMapUv, min( length( dFdx( vPlace ) ), length( dFdy( vPlace ) ) ) );
          diffuseColor.rgb *= seen * strewn( vPlace ) * look.own;
        #endif`,
      )
  }
  // materials of one kind are one program
  material.customProgramCacheKey = () => `weave ${kind}`
}
