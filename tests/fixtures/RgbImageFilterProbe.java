import java.awt.image.*;
import java.util.Arrays;

public class RgbImageFilterProbe extends RGBImageFilter {
    final boolean fade;
    RgbImageFilterProbe(boolean indexed, boolean fade) {
        this.canFilterIndexColorModel = indexed;
        this.fade = fade;
    }
    public int filterRGB(int x, int y, int rgb) {
        System.out.println("rgb " + x + "," + y + " " + rgb);
        return (rgb ^ 0x00001122 ^ (x + 3*y & 255)) & (fade ? 0x7fffffff : -1);
    }
    static void read(ImageProducer source, boolean indexed, boolean fade) throws Exception {
        ImageFilter filter = new RgbImageFilterProbe(indexed,fade);
        PixelGrabber grab = new PixelGrabber(new FilteredImageSource(source,filter),0,0,-1,-1,null,0,0);
        if (!grab.grabPixels(1000)) throw new AssertionError();
        System.out.println(Arrays.toString((int[])grab.getPixels()));
    }
    public static void main(String[] args) throws Exception {
        int[] data = {0xff010203,0x40808080,0xffff0000,0xff00ff00,0xff0000ff,0xffffffff};
        read(new MemoryImageSource(3,2,data,3,-3),true,false);
        byte[] values = {0,1,2,3,2,1};
        IndexColorModel colors = new IndexColorModel(2,4,values,values,values,2);
        MemoryImageSource src = new MemoryImageSource(3,2,colors,values,0,3);
        read(src,false,false);
        read(src,true,false);
        read(src,true,true);
        PixelGrabber grab = new PixelGrabber(src,0,0,2,2,new int[4],0,2);
        RgbImageFilterProbe copy = (RgbImageFilterProbe)new RgbImageFilterProbe(false,false).getFilterInstance(grab);
        copy.setDimensions(2,2);
        copy.filterRGBPixels(0,0,2,2,data,1,3);
        System.out.println(Arrays.toString(data));
        System.out.println(Arrays.toString((int[])grab.getPixels()));
        copy.substituteColorModel(colors,colors);
        System.out.println(copy.origmodel == colors && copy.newmodel == colors);
    }
}
