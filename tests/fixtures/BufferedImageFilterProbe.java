import java.awt.RenderingHints;
import java.awt.geom.*;
import java.awt.image.*;
import java.util.Arrays;
import java.util.Hashtable;

public class BufferedImageFilterProbe implements ImageConsumer, BufferedImageOp {
    boolean shrink;
    int outputType;
    public BufferedImage filter(BufferedImage src, BufferedImage dst) {
        System.out.println("input " + src.getType() + " " + src.getWidth() + "x" + src.getHeight()
            + " " + (dst == null) + " " + src.getRGB(0,0));
        if (outputType != 0) return new BufferedImage(1,1,outputType);
        if (!shrink) return src;
        BufferedImage out = new BufferedImage(1,1,BufferedImage.TYPE_INT_ARGB);
        out.setRGB(0,0,src.getRGB(src.getWidth()-1,src.getHeight()-1));
        return out;
    }
    public Rectangle2D getBounds2D(BufferedImage src) { return null; }
    public Point2D getPoint2D(Point2D src,Point2D dst) { return null; }
    public BufferedImage createCompatibleDestImage(BufferedImage src,ColorModel cm) { return null; }
    public RenderingHints getRenderingHints() { return null; }
    public void setDimensions(int w,int h) { System.out.println("size " + w + "x" + h); }
    public void setColorModel(ColorModel cm) { System.out.println("indexed " + (cm instanceof IndexColorModel)); }
    public void setProperties(Hashtable<?,?> properties) {}
    public void setHints(int hints) {}
    public void imageComplete(int status) { System.out.println("done " + status); }
    public void setPixels(int x,int y,int w,int h,ColorModel cm,int[] data,int off,int stride) {
        System.out.println("ints " + off + "/" + stride + " " + Arrays.toString(data));
    }
    public void setPixels(int x,int y,int w,int h,ColorModel cm,byte[] data,int off,int stride) {
        System.out.println("bytes " + off + "/" + stride + " " + Arrays.toString(data));
    }
    static void read(ImageProducer src,BufferedImageOp op) throws Exception {
        BufferedImageFilter template = new BufferedImageFilter(op);
        System.out.println(template.getBufferedImageOp() == op);
        PixelGrabber grab = new PixelGrabber(new FilteredImageSource(src,template),0,0,-1,-1,null,0,0);
        System.out.println(grab.grabPixels(1000) + " " + grab.getWidth() + "x" + grab.getHeight()
            + " " + Arrays.toString((int[])grab.getPixels()));
    }
    public static void main(String[] args) throws Exception {
        try { new BufferedImageFilter(null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        BufferedImageFilterProbe op = new BufferedImageFilterProbe();
        int[] data = {0xff000001,0xff010203,0xff040506,0xffabcdef};
        MemoryImageSource src = new MemoryImageSource(2,2,data,2,-2);
        read(src,op);
        read(src,new RescaleOp(1f,3f,null));
        byte[] p = {1,2,3,0};
        ColorModel indexed = new IndexColorModel(2,4,p,p,p,2);
        read(new MemoryImageSource(2,2,indexed,p,0,2),op);
        op.shrink = true;
        read(src,op);
        op.shrink = false;
        ImageFilter f = new BufferedImageFilter(op).getFilterInstance(op);
        f.setDimensions(2,2);
        f.setColorModel(indexed);
        f.setPixels(-1,0,3,1,indexed,p,0,3);
        f.setPixels(0,1,2,1,indexed,p,2,2);
        f.imageComplete(SINGLEFRAMEDONE);
        ColorModel rgb = ColorModel.getRGBdefault();
        f.setPixels(1,1,1,1,rgb,data,1,1);
        f.imageComplete(STATICIMAGEDONE);
        op.outputType = BufferedImage.TYPE_USHORT_565_RGB;
        try { f.imageComplete(STATICIMAGEDONE); }
        catch (ClassCastException e) { System.out.println("ushort"); }
        op.outputType = BufferedImage.TYPE_BYTE_GRAY;
        try { f.imageComplete(STATICIMAGEDONE); }
        catch (InternalError e) { System.out.println("gray"); }
        op.outputType = 0;
        f.imageComplete(IMAGEABORTED);
        f.imageComplete(STATICIMAGEDONE);
        f.setDimensions(0,2);
        try { f.setPixels(0,0,-1,1,rgb,data,0,1); }
        catch (IllegalArgumentException e) { System.out.println("negative"); }
    }
}
