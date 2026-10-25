"""Stable GeoJSON comparison, independent of discarded runtime folders."""
def difference(a, b, path='', coordinate_tolerance=None):
    if coordinate_tolerance is None:
        crs = ((b.get('crs') or {}).get('properties') or {}).get('name','') if isinstance(b,dict) else ''
        coordinate_tolerance = 1e-9 if crs.endswith('4326') or 'CRS84' in crs else 0.001
    if isinstance(a,bool) or isinstance(b,bool):
        return [] if type(a) is type(b) and a==b else [dict(path=path,native=a,reference=b)]
    if isinstance(a,(int,float)) and isinstance(b,(int,float)):
        tolerance = coordinate_tolerance if '/geometry/coordinates' in path else 0
        return [] if abs(a-b)<=tolerance else [dict(path=path,native=a,reference=b)]
    if type(a) is not type(b):
        return [dict(path=path,native=a,reference=b)]
    if isinstance(a,dict):
        return sum((difference(a.get(k),b.get(k),f'{path}/{k}',coordinate_tolerance)
                    for k in sorted(a.keys()|b.keys()) if k!='timeStamp'),[])
    if isinstance(a,list):
        if len(a)!=len(b):
            return [dict(path=path+'/length',native=len(a),reference=len(b))]
        return sum((difference(x,y,f'{path}/{i}',coordinate_tolerance) for i,(x,y) in enumerate(zip(a,b))),[])
    return [] if a==b else [dict(path=path,native=a,reference=b)]
