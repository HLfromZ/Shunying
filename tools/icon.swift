import AppKit

// Same brackets and slanted aperture as the in-app mark.
let target = URL(fileURLWithPath: CommandLine.arguments[1])
for size in [16, 32, 128, 256, 512] {
    for factor in [1,2] {
        let n=size*factor
        let bitmap=NSBitmapImageRep(bitmapDataPlanes:nil, pixelsWide:n, pixelsHigh:n,
            bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
        let name = "icon_\(size)x\(size)" + (factor == 2 ? "@2x" : "") + ".png"
        let ctx=NSGraphicsContext(bitmapImageRep:bitmap)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current=ctx
        let p=ctx.cgContext
        p.scaleBy(x:CGFloat(n)/128,y:CGFloat(n)/128)
        p.setFillColor(CGColor(red:0.105,green:0.131,blue:0.165,alpha:1))
        p.fill(CGRect(x:8,y:8,width:112,height:112))
        p.translateBy(x:64,y:64)
        let light=CGColor(red:0.71,green:0.81,blue:0.90,alpha:1)
        p.setStrokeColor(light)
        p.setLineWidth(6)
        for i in [-1,1] {
            for j in [-1,1] {
                p.move(to:CGPoint(x:i*13,y:j*32))
                p.addLine(to:CGPoint(x:i*35,y:j*32))
                p.addLine(to:CGPoint(x:i*35,y:j*10))
                p.strokePath()
            }
        }
        p.setFillColor(light)
        p.addLines(between:[CGPoint(x:-23,y:-17),CGPoint(x:-4,y:17),CGPoint(x:23,y:17),CGPoint(x:4,y:-17)])
        p.closePath()
        p.fillPath()
        ctx.flushGraphics()
        NSGraphicsContext.restoreGraphicsState()
        try bitmap.representation(using:.png,properties:[:])!.write(to:target.appendingPathComponent(name))
    }
}
