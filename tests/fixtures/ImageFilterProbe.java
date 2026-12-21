import java.awt.Rectangle;
import java.awt.image.*;
import java.util.Arrays;
import java.util.Hashtable;

public class ImageFilterProbe implements ImageConsumer {
    static class Tagged extends ImageFilter {
        int frames;
        public String toString() { return "tagged"; }
        public void imageComplete(int status) {
            System.out.println("callback " + (++frames) + " " + (consumer != null));
            super.imageComplete(status);
        }
    }
    static class Tracker extends MemoryImageSource {
        Tracker(int[] pixels, Hashtable<String,String> properties) {
            super(4,3,pixels,8,-4,properties);
        }
        public void requestTopDownLeftRightResend(ImageConsumer ic) {
            System.out.println("resend " + isConsumer(ic));
        }
    }
    final String name;
    ImageFilterProbe(String name) { this.name = name; }
    public void setDimensions(int w, int h) { System.out.println(name + " " + w + "x" + h); }
    public void setColorModel(ColorModel model) { System.out.println(name + " model " + model.hasAlpha()); }
    public void setProperties(Hashtable<?,?> properties) {
        Rectangle crop = (Rectangle)properties.get("croprect");
        if (crop != null)
            System.out.println("crop " + crop.x + " " + crop.y + " " + crop.width + " " + crop.height);
        else
            System.out.println("properties " + properties.get("filters"));
    }
    public void setHints(int hints) { System.out.println(name + " hints " + hints); }
    public void imageComplete(int status) { System.out.println(name + " done " + status); }
    public void setPixels(int x,int y,int w,int h,ColorModel cm,int[] data,int off,int stride) {
        System.out.println(name + " ints " + x + "," + y + " " + w + "x" + h + " " + off + "/" + stride);
    }
    public void setPixels(int x,int y,int w,int h,ColorModel cm,byte[] data,int off,int stride) {
        System.out.println(name + " bytes " + x + "," + y + " " + w + "x" + h + " " + off + "/" + stride);
    }
    static void read(ImageProducer source, ImageFilter filter) throws Exception {
        FilteredImageSource filtered = new FilteredImageSource(source,filter);
        PixelGrabber grab = new PixelGrabber(filtered,0,0,-1,-1,null,0,0);
        System.out.println(grab.grabPixels(1000) + " " + grab.status() + " " + filtered.isConsumer(grab));
        System.out.println(Arrays.toString((int[])grab.getPixels()));
    }
    public static void main(String[] args) throws Exception {
        int[] data = {0,1,2,3,4,5,6,7,8,9,10,11};
        Hashtable<String,String> props = new Hashtable<>();
        props.put("filters","seed/");
        Tracker source = new Tracker(data,props);
        read(source,new ImageFilter());
        read(source,new CropImageFilter(1,1,2,2));
        read(source,new CropImageFilter(-1,-1,4,3));
        read(source,new CropImageFilter(5,2,1,2));
        byte[] p = {0,1,2,3,1,2,3,0};
        IndexColorModel cm = new IndexColorModel(2,4,p,p,p);
        read(new MemoryImageSource(4,2,cm,p,0,4),new CropImageFilter(1,0,3,2));
        source.setAnimated(true);
        ImageFilterProbe a = new ImageFilterProbe("a");
        ImageFilterProbe b = new ImageFilterProbe("b");
        Tagged template = new Tagged();
        FilteredImageSource pipeline = new FilteredImageSource(source,template);
        pipeline.requestTopDownLeftRightResend(a);
        pipeline.addConsumer(a);
        pipeline.addConsumer(a);
        pipeline.startProduction(b);
        pipeline.requestTopDownLeftRightResend(b);
        System.out.println("registered " + pipeline.isConsumer(a) + " " + pipeline.isConsumer(b));
        source.newPixels(2,0,2,2);
        pipeline.removeConsumer(a);
        pipeline.removeConsumer(a);
        source.newPixels();
        pipeline.removeConsumer(b);
        System.out.println("template " + template.frames + " " + props.get("filters"));
        FilteredImageSource cropped = new FilteredImageSource(source,new CropImageFilter(1,1,3,2));
        cropped.startProduction(a);
        source.newPixels(0,0,1,1);
        source.newPixels(2,1,2,2);
        cropped.removeConsumer(a);
        ImageFilter direct = new CropImageFilter(1,1,3,2).getFilterInstance(b);
        direct.setPixels(2,1,Integer.MAX_VALUE,2,cm,p,1,4);
        direct.setPixels(0,0,2,2,cm,p,0,4);
    }
}
