import java.awt.RenderingHints;
import java.awt.geom.*;
import java.awt.image.*;
import java.util.Arrays;

public class AffineTransformOpProbe {
    static void image(BufferedImage im) {
        int w = im.getWidth(), h = im.getHeight();
        System.out.println(im.getType() + " " + w + "x" + h + " "
            + Arrays.toString(im.getRGB(0,0,w,h,null,0,w)));
    }
    static void raster(Raster r) {
        int x=r.getMinX(), y=r.getMinY(), w=r.getWidth(), h=r.getHeight();
        System.out.println(x + "," + y + " " + w + "x" + h + " "
            + Arrays.toString(r.getPixels(x,y,w,h,(int[])null)));
    }
    public static void main(String[] args) throws Exception {
        System.out.println(AffineTransformOp.class.getField("TYPE_BICUBIC").getInt(null));
        BufferedImage im = new BufferedImage(3,2,BufferedImage.TYPE_INT_ARGB);
        int[] colors = {0xff000000,0xff402080,0xff808080,0xff008040,0xff204000,0xff404020};
        im.setRGB(0,0,3,2,colors,0,3);
        for (int i=1;i<=3;i++) {
            AffineTransform tx = AffineTransform.getScaleInstance(2,2);
            AffineTransformOp op = new AffineTransformOp(tx,i);
            tx.setToIdentity();
            op.getTransform().setToIdentity();
            Point2D pt = op.getPoint2D(new Point2D.Double(3,4),null);
            RenderingHints hints=op.getRenderingHints();
            System.out.println(hints.get(RenderingHints.KEY_INTERPOLATION));
            System.out.println(pt.getX() + "," + pt.getY() + " " + (hints == op.getRenderingHints())
                + " " + new AffineTransformOp(tx,hints).getInterpolationType());
            image(op.filter(im,null));
            raster(op.filter(im.getRaster(),null));
        }
        AffineTransform tx = AffineTransform.getTranslateInstance(2,1);
        AffineTransformOp move = new AffineTransformOp(tx,null);
        image(move.filter(im,null));
        WritableRaster translated = im.getRaster().createWritableTranslatedChild(7,-2);
        raster(move.filter(translated,null));
        BufferedImage dst = new BufferedImage(4,3,BufferedImage.TYPE_INT_ARGB);
        dst.setRGB(0,0,0xff010203);
        System.out.println(dst == move.filter(im,dst));
        image(dst);
        AffineTransform rotate = new AffineTransform(0,1,-1,0,2,0);
        image(new AffineTransformOp(rotate,1).filter(im,null));
        AffineTransform mirror = new AffineTransform(-1,0,0,1,3,0);
        raster(new AffineTransformOp(mirror,1).filter(im.getRaster(),null));
        image(new AffineTransformOp(AffineTransform.getTranslateInstance(-1,0),1).filter(im,null));
        RenderingHints quality = new RenderingHints(RenderingHints.KEY_RENDERING,RenderingHints.VALUE_RENDER_QUALITY);
        AffineTransformOp shear = new AffineTransformOp(AffineTransform.getShearInstance(-0.5,0.25),quality);
        Rectangle2D r = shear.getBounds2D(im);
        System.out.println(r.getX()+" "+r.getY()+" "+r.getWidth()+" "+r.getHeight());
        System.out.println((shear.getRenderingHints()==quality)+" "+shear.getInterpolationType());
        BufferedImage rgb = new BufferedImage(3,2,BufferedImage.TYPE_INT_RGB);
        image(shear.createCompatibleDestImage(rgb,null));
        image(shear.createCompatibleDestImage(rgb,rgb.getColorModel()));
        try { new AffineTransformOp(AffineTransform.getScaleInstance(0,1),1); }
        catch (ImagingOpException e) { System.out.println("singular"); }
        try { new AffineTransformOp(tx,4); }
        catch (IllegalArgumentException e) { System.out.println("mode"); }
        try { move.filter(im,im); }
        catch (IllegalArgumentException e) { System.out.println("alias"); }
        try { move.filter(im.getRaster(),new BufferedImage(1,1,BufferedImage.TYPE_BYTE_GRAY).getRaster()); }
        catch (IllegalArgumentException e) { System.out.println("bands"); }
        try { new AffineTransformOp(AffineTransform.getTranslateInstance(-4,1),1).createCompatibleDestImage(im,null); }
        catch (RasterFormatException e) { System.out.println("width"); }
    }
}
