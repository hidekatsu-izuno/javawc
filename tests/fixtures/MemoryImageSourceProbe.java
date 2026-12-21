import java.awt.image.*;
import java.util.Hashtable;

public class MemoryImageSourceProbe implements ImageConsumer {
    final String name;
    final MemoryImageSource source;
    final int behavior;
    static Object expected;
    static ColorModel model;

    MemoryImageSourceProbe(String name, MemoryImageSource source, int behavior) {
        this.name = name;
        this.source = source;
        this.behavior = behavior;
    }
    public void setDimensions(int width, int height) {
        System.out.println(name + " size " + width + "x" + height);
        if (behavior == 1) source.removeConsumer(this);
        if (behavior == 2) throw new IllegalArgumentException();
        if (behavior == 3) throw new AssertionError();
    }
    public void setProperties(Hashtable<?,?> props) {
        System.out.println(name + " properties " + props.get("tag"));
    }
    public void setColorModel(ColorModel cm) {
        System.out.println(name + " model " + (cm == model));
    }
    public void setHints(int hints) {
        System.out.println(name + " hints " + hints);
    }
    public void imageComplete(int status) {
        System.out.println(name + " complete " + status);
        if (behavior == 4 && status == STATICIMAGEDONE) source.removeConsumer(this);
    }
    void record(int x, int y, int w, int h, ColorModel cm, Object data, int off, int scan) {
        if (expected != data || cm != model) throw new AssertionError();
        System.out.println(name + " region " + x + "," + y + " " + w + "x" + h + " " + off + "/" + scan);
        for (int row = 0; row < h; row++) {
            for (int col = 0; col < w; col++) {
                int i = off + row * scan + col;
                int pixel = data instanceof int[] ? ((int[])data)[i] : ((byte[])data)[i] & 255;
                System.out.println("pixel " + pixel);
            }
        }
    }
    public void setPixels(int x, int y, int w, int h, ColorModel cm, int[] data, int off, int scan) {
        record(x,y,w,h,cm,data,off,scan);
    }
    public void setPixels(int x, int y, int w, int h, ColorModel cm, byte[] data, int off, int scan) {
        record(x,y,w,h,cm,data,off,scan);
    }

    static void once(ImageProducer producer, int behavior) {
        MemoryImageSourceProbe client = new MemoryImageSourceProbe("once", (MemoryImageSource)producer, behavior);
        try {
            producer.startProduction(client);
        } catch (AssertionError expectedError) {
            if (behavior != 3) throw expectedError;
            System.out.println("error propagated");
        }
        System.out.println("registered " + producer.isConsumer(client));
        producer.removeConsumer(client);
    }

    static void palette(IndexColorModel colors) {
        System.out.println("palette " + colors.getPixelSize() + " " + colors.getTransferType()
                + " " + colors.getMapSize() + " " + colors.getTransparency()
                + " " + colors.getTransparentPixel() + " " + colors.hasAlpha());
        int[] values = new int[colors.getMapSize()];
        colors.getRGBs(values);
        for (int i = 0; i < values.length; i++) {
            if (values[i] != colors.getRGB(i)) throw new AssertionError();
            System.out.println(values[i]);
        }
        System.out.println(colors.getRGB(-1));
    }
    static void palettes() {
        byte[] r = {0, 55, -128, -1};
        byte[] g = {4, -1, 42, 0};
        byte[] b = {12, 0, -1, 64};
        byte[] alpha = {-1, 0, 100, 0};
        palette(new IndexColorModel(1, 2, r, g, b));
        palette(new IndexColorModel(2, 4, r, g, b, 1));
        palette(new IndexColorModel(3, 4, r, g, b, 12));
        palette(new IndexColorModel(5, 4, r, g, b, null));
        IndexColorModel copied = new IndexColorModel(8, 4, r, g, b, alpha);
        r[1] = alpha[1] = 99;
        palette(copied);
        palette(new IndexColorModel(16, 4, r, g, b));
        try {
            new IndexColorModel(0, 1, r, g, b);
            throw new AssertionError();
        } catch (IllegalArgumentException ok) {}
        try {
            new IndexColorModel(8, 5, r, g, b);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException ok) {}
    }
    public static void main(String[] args) {
        palettes();
        int[] ints = {0,1,2,3,4,5,6,7,8};
        expected = ints;
        model = ColorModel.getRGBdefault();
        Hashtable<String,String> props = new Hashtable<>();
        props.put("tag", "original");
        MemoryImageSource src = new MemoryImageSource(3,2,ints,1,4,props);
        props.put("tag", "updated");
        for (int i = 0; i <= 4; i++) once(src, i);
        once(new MemoryImageSource(2,2,ints,5,-4),0);
        once(new MemoryImageSource(2,2,model,ints,1,4),0);
        once(new MemoryImageSource(2,2,model,ints,1,4,null),0);

        src.setAnimated(true);
        MemoryImageSourceProbe a = new MemoryImageSourceProbe("a",src,0);
        MemoryImageSourceProbe b = new MemoryImageSourceProbe("b",src,0);
        src.addConsumer(a);
        src.startProduction(a);
        src.addConsumer(b);
        src.requestTopDownLeftRightResend(a);
        ints[6] = -22;
        src.newPixels(1,1,8,8);
        src.newPixels(-1,-1,3,2,false);
        src.newPixels(9,9,1,1,false);
        src.newPixels(9,9,1,1,true);
        src.setFullBufferUpdates(true);
        src.setFullBufferUpdates(true);
        src.newPixels(1,1,1,1);
        src.removeConsumer(b);
        src.setFullBufferUpdates(false);
        byte[] bytes = {10,11,12,13,14,-1};
        expected = bytes;
        model = new IndexColorModel(8, 2, bytes, bytes, bytes);
        src.newPixels(bytes,model,0,3);
        src.newPixels();
        once(new MemoryImageSource(3,2,model,bytes,0,3),0);
        once(new MemoryImageSource(3,2,model,bytes,0,3,props),0);
        expected = ints;
        model = ColorModel.getRGBdefault();
        src.newPixels(ints,model,1,4);
        src.setAnimated(false);
        src.newPixels();
        System.out.println("done " + src.isConsumer(a));
    }
}
