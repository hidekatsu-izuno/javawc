import java.awt.Rectangle;
import java.awt.RenderingHints;
import java.awt.geom.AffineTransform;
import java.awt.geom.Rectangle2D;
import java.awt.image.*;
import java.awt.image.renderable.*;
import java.util.Hashtable;
import java.util.Vector;

public class RenderableProbe implements ContextualRenderedImageFactory, ImageConsumer {
    static class Block extends ParameterBlock {
        int size() { return sources.size() + parameters.size(); }
    }

    public static void main(String[] args) {
        ParameterBlock b = new Block();
        b.add((byte) -4).add('Z').add((short) 23).add(42).add(10000000000L).add(1.5f).add(1.25).add("label").add(true);
        for (Class<?> type : b.getParamClasses()) System.out.println(type.getName());
        System.out.println(b.getByteParameter(0) + " " + b.getCharParameter(1) + " " + b.getShortParameter(2));
        System.out.println(b.getIntParameter(3) + " " + b.getLongParameter(4) + " " + b.getFloatParameter(5) + " " + b.getDoubleParameter(6));
        ParameterBlock copy = (ParameterBlock) b.clone();
        ParameterBlock shallow = (ParameterBlock) b.shallowClone();
        System.out.println(((Block) copy).size() + " " + ((Block) shallow).size());
        b.set(5, 3).set(6, 10).setSource("src", 2);
        System.out.println(copy.getIntParameter(3) + " " + shallow.getIntParameter(3) + " " + b.getNumParameters());
        System.out.println(copy.getNumSources() + " " + shallow.getNumSources() + " " + b.getSource(0));
        try { b.getParamClasses(); } catch (NullPointerException expected) { System.out.println("gap"); }
        try { b.getDoubleParameter(3); } catch (ClassCastException expected) { System.out.println("cast"); }
        b.removeParameters();
        b.removeSources();
        System.out.println(b.getNumParameters() + " " + b.getNumSources() + " " + shallow.getNumSources());
        Vector<Object> sources = new Vector<>();
        Vector<Object> parameters = new Vector<>();
        b = new ParameterBlock(sources, parameters);
        System.out.println((b.getSources() == sources) + " " + (b.getParameters() == parameters));
        AffineTransform t = AffineTransform.getScaleInstance(2, 3);
        Rectangle area = new Rectangle(1, 2, 3, 4);
        RenderingHints hints = new RenderingHints(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        RenderContext context = new RenderContext(t, area, hints);
        t.translate(2, 3);
        context.getTransform().translate(4, 5);
        RenderContext other = (RenderContext) context.clone();
        context.concatenateTransform(AffineTransform.getTranslateInstance(4, 5));
        context.preConcatenateTransform(AffineTransform.getTranslateInstance(7, 8));
        System.out.println(context.getTransform().getTranslateX() + " " + context.getTransform().getTranslateY() + " " + other.getTransform().getTranslateX());
        System.out.println((other.getAreaOfInterest() == area) + " " + (other.getRenderingHints() == hints));

        RenderableProbe factory = new RenderableProbe();
        RenderableImageOp source = new RenderableImageOp(factory, b.add(7));
        b.set(8, 0);
        System.out.println(source.getProperty("id") + " " + source.getPropertyNames()[0] + " " + source.isDynamic() + " " + (source.getSources() == null));
        RenderableImageOp op = new RenderableImageOp(factory, b.addSource(source));
        System.out.println(op.getWidth() + " " + op.getHeight() + " " + op.getMinX() + " " + op.getMinY());
        System.out.println((op.getSources().firstElement() == source) + " " + (op.getParameterBlock().getRenderableSource(0) == source));
        RenderedImage image = op.createScaledRendering(6, 4, hints);
        Raster snapshot = image.getData();
        ((BufferedImage)image).setRGB(1, 0, 0);
        System.out.println(snapshot.getSample(1, 0, 0));
        System.out.println(op.setParameterBlock(b).getIntParameter(0) + " " + (op.getParameterBlock() == b));

        RenderableImageProducer producer = new RenderableImageProducer(source, null);
        producer.addConsumer(factory);
        producer.addConsumer(factory);
        System.out.println(producer.isConsumer(factory));
        producer.run();
        producer.setRenderContext(context);
        producer.run();
        producer.removeConsumer(factory);
        System.out.println(producer.isConsumer(factory));
        checkPackedSamples();
    }

    private static void checkPackedSamples() {
        for (int type = BufferedImage.TYPE_INT_RGB; type <= BufferedImage.TYPE_BYTE_INDEXED; type++) {
            BufferedImage image = new BufferedImage(4, 3, type);
            image.setRGB(2, 1, 0x93456a23);
            Raster data = image.getSubimage(1, 1, 2, 1).getData();
            int[] samples = data.getPixel(1, 0, (int[]) null);
            try {
                int pixel = image.getColorModel().getDataElement(samples, 0);
                System.out.println(type + " " + Integer.toHexString(pixel));
            } catch (IllegalArgumentException e) {
                System.out.println(type + " " + e.getMessage());
            } catch (ArrayIndexOutOfBoundsException e) {
                System.out.println(type + " palette");
            }
        }
        ColorModel rgb = ColorModel.getRGBdefault();
        System.out.println(Integer.toHexString(rgb.getDataElement(new int[]{0, 1, 2, 3, 255}, 1)));
        try {
            rgb.getDataElement(new int[]{1, 2, 3}, 0);
        } catch (ArrayIndexOutOfBoundsException e) {
            System.out.println("short");
        }
    }

    public RenderContext mapRenderContext(int n, RenderContext c, ParameterBlock p, RenderableImage img) {
        System.out.println("map " + n);
        return c;
    }

    public RenderedImage create(RenderContext c, ParameterBlock p) {
        System.out.println("draw " + p.getIntParameter(0) + " " + c.getTransform().getScaleX());
        if (p.getNumSources() > 0) return p.getRenderedSource(0);
        BufferedImage im = new BufferedImage(3, 2, BufferedImage.TYPE_INT_ARGB);
        im.setRGB(1, 0, 0x80402010);
        im.setRGB(2, 1, 0xffabcdef);
        return im;
    }

    public RenderedImage create(ParameterBlock p, RenderingHints h) { return null; }
    public Rectangle2D getBounds2D(ParameterBlock p) { return new Rectangle(-1, -2, 3, 2); }
    public Object getProperty(ParameterBlock p, String s) { return p.getIntParameter(0); }
    public String[] getPropertyNames() { return new String[] { "id" }; }
    public boolean isDynamic() { return false; }
    public void setDimensions(int w, int h) { System.out.println("size " + w + " " + h); }
    public void setProperties(Hashtable<?, ?> p) {}
    public void setColorModel(ColorModel m) {}
    public void setHints(int h) { System.out.println("hints " + h); }
    public void setPixels(int x, int y, int w, int h, ColorModel m, int[] row, int offset, int stride) {
        System.out.println("row " + y + " " + Integer.toHexString(row[1]) + " " + Integer.toHexString(row[2]));
    }
    public void setPixels(int x, int y, int w, int h, ColorModel m, byte[] row, int offset, int stride) {}
    public void imageComplete(int n) { System.out.println("done " + n); }
}
