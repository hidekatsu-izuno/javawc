import java.awt.image.*;
import java.util.Arrays;
import java.util.Hashtable;

public class ScaleFilterProbe implements ImageConsumer {
    static final int[] data = {
        0x00123456,0xff0077ff,0x80aa0011,0x01020304,0xffff00ff,
        0xff000000,0xffffffff,0x4080ff00,0x00000000,0x7fff0102,
        0x55aa00ff,0xaa550011,0xff008000,0x800080ff,0x12f1e2d3
    };
    static final ColorModel rgb = ColorModel.getRGBdefault();
    static final byte[] palette = {0,32,100,-1};
    static final IndexColorModel colors = new IndexColorModel(2,4,palette,palette,palette,1);
    static final byte[] codes = {1,2,3,2,1,0,0,1,2,3,3,1,1,2,0};

    static class Inspect extends ReplicateScaleFilter {
        Inspect(int w,int h) { super(w,h); }
        void check() {
            System.out.println(srcWidth+" "+srcHeight+" "+destWidth+" "+destHeight);
            System.out.println(Arrays.toString(srcrows));
            System.out.println(Arrays.toString(srccols));
            System.out.println(outpixbuf instanceof byte[]);
        }
    }
    public void setDimensions(int w,int h) { System.out.println("dimensions "+w+" "+h); }
    public void setColorModel(ColorModel cm) {}
    public void setProperties(Hashtable<?,?> props) { System.out.println("props "+props.get("rescale")); }
    public void setHints(int hints) { System.out.println("hints "+hints); }
    public void imageComplete(int status) {}
    public void setPixels(int x,int y,int w,int h,ColorModel cm,int[] pixels,int off,int scan) {
        System.out.println("ints "+x+" "+y+" "+w+" "+h+" "+off+" "+scan+" "+Arrays.toString(Arrays.copyOfRange(pixels,off,off+w)));
    }
    public void setPixels(int x,int y,int w,int h,ColorModel cm,byte[] pixels,int off,int scan) {
        System.out.println("bytes "+x+" "+y+" "+w+" "+h+" "+off+" "+scan+" "+Arrays.toString(Arrays.copyOfRange(pixels,off,off+w)));
    }
    static void read(ImageProducer src, ImageFilter op) throws Exception {
        PixelGrabber grab = new PixelGrabber(new FilteredImageSource(src,op),0,0,-1,-1,null,0,0);
        if (!grab.grabPixels(2000)) throw new AssertionError();
        System.out.println(grab.getWidth()+"x"+grab.getHeight()+" "+Arrays.toString((int[])grab.getPixels()));
    }
    static void split(boolean indexed, int w,int h,int hints) {
        ImageFilter f = new AreaAveragingScaleFilter(w,h).getFilterInstance(new ScaleFilterProbe());
        f.setDimensions(5,3);
        f.setHints(hints);
        for (int y=0;y<3;y++) {
            if (indexed) f.setPixels(0,y,5,1,colors,codes,5*y,5);
            else f.setPixels(0,y,5,1,rgb,data,5*y,5);
        }
    }
    public static void main(String[] args) throws Exception {
        try { new ReplicateScaleFilter(1,0); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        try { new AreaAveragingScaleFilter(0,3); throw new AssertionError(); }
        catch (IllegalArgumentException expected) {}
        MemoryImageSource ints = new MemoryImageSource(5,3,data,10,-5);
        MemoryImageSource bytes = new MemoryImageSource(5,3,colors,codes,0,5);
        for (int[] size : new int[][]{{1,1},{3,2},{9,7},{2,6},{-1,2},{6,-1},{-1,-1},{5,3}}) {
            int w=size[0], h=size[1];
            read(ints,new ReplicateScaleFilter(w,h));
            read(ints,new AreaAveragingScaleFilter(w,h));
            read(bytes,new ReplicateScaleFilter(w,h));
            read(bytes,new AreaAveragingScaleFilter(w,h));
        }
        split(true,3,2,6);
        split(false,7,8,6);
        split(true,3,5,1);
        split(false,8,2,2);
        Inspect view = (Inspect)new Inspect(7,5).getFilterInstance(new ScaleFilterProbe());
        view.setDimensions(5,3);
        Hashtable<String,String> props = new Hashtable<>();
        props.put("rescale","12x6");
        view.setProperties(props);
        System.out.println(props.get("rescale"));
        view.setPixels(1,1,3,2,colors,codes,6,5);
        view.check();
        view.setPixels(2,0,2,2,rgb,data,2,5);
        view.check();
    }
}
