import java.awt.RenderingHints;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;
import java.awt.image.BandCombineOp;
import java.awt.image.BufferedImage;
import java.awt.image.BufferedImageOp;
import java.awt.image.ColorModel;
import java.awt.image.ImagingOpException;
import java.awt.image.Raster;
import java.awt.image.RasterOp;
import java.awt.image.WritableRaster;
import java.util.Arrays;

public class BandCombineProbe {
    private static void pixels(Raster r) {
        System.out.println(r.getMinX() + " " + r.getMinY() + " " + r.getNumBands() + " "
                + Arrays.toString(r.getPixels(r.getMinX(), r.getMinY(),
                        r.getWidth(), r.getHeight(), (int[]) null)));
    }

    private static void coordinates(RasterOp op, Raster src) {
        Rectangle2D bounds = op.getBounds2D(src);
        System.out.println(bounds.getX() + " " + bounds.getY() + " "
                + bounds.getWidth() + " " + bounds.getHeight());
        Point2D p = new Point2D.Double(16777217, -0.375);
        Point2D copy = op.getPoint2D(p, null);
        System.out.println((copy instanceof Point2D.Float) + " " + (copy != p)
                + " " + (long) copy.getX() + " " + copy.getY());
        Point2D dst = new Point2D.Double();
        System.out.println((op.getPoint2D(p, dst) == dst) + " "
                + (long) dst.getX() + " " + dst.getY());
        System.out.println(op.getPoint2D(p, p) == p);
    }

    private static void combine(int type) {
        WritableRaster src = new BufferedImage(2, 2, type).getRaster()
                .createWritableTranslatedChild(-3, 7);
        src.setPixels(-3, 7, 2, 2, new int[]{
                3, 6, 1,  50, 60, 70,
                17, 9, 44,  251, 254, 255
        });
        float[][] matrix = {
            {0, 0.5f, 0.25f, 1.5f},
            {1, -1, 0, 0.75f, 88}, // Longer rows are truncated to the first row width.
            {0, 0, 2, -4.5f}
        };
        RenderingHints hints = new RenderingHints(RenderingHints.KEY_RENDERING,
                RenderingHints.VALUE_RENDER_QUALITY);
        BandCombineOp combine = new BandCombineOp(matrix, hints);
        RasterOp op = combine;
        matrix[0][0] = 99;
        matrix[1] = null;
        float[][] snapshot = combine.getMatrix();
        snapshot[0][1] = 33;
        snapshot[2] = null;
        for (float[] row : combine.getMatrix()) System.out.println(Arrays.toString(row));
        System.out.println(op.getRenderingHints() == hints);
        coordinates(op, src);
        pixels(op.createCompatibleDestRaster(src));
        pixels(op.filter(src, null));
        pixels(src);

        // Reduce to one band, preserving the supplied destination's own origin.
        RasterOp gray = new BandCombineOp(new float[][]{{0.25f, 0.5f, 0.25f}}, null);
        WritableRaster mono = new BufferedImage(2, 2, BufferedImage.TYPE_BYTE_GRAY)
                .getRaster().createWritableTranslatedChild(8, -1);
        System.out.println(gray.getRenderingHints() == null);
        System.out.println(gray.filter(src, mono) == mono);
        pixels(mono);

        // Expand a single sample to three components, using a constant column.
        RasterOp expand = new BandCombineOp(new float[][]{{1, 0}, {0, 123}, {-1, 255}}, null);
        WritableRaster rgb = new BufferedImage(2, 2, type).getRaster();
        System.out.println(expand.filter(mono, rgb) == rgb);
        pixels(rgb);

        // In-place filtering reads all source bands before writing any of them.
        RasterOp swap = new BandCombineOp(new float[][]{{0,0,1}, {0,1,0}, {1,0,0}}, null);
        System.out.println(swap.filter(src, src) == src);
        pixels(src);
        errors(src, mono, op, gray);
    }

    private static void errors(Raster src, WritableRaster mono, RasterOp op, RasterOp gray) {
        try { new BandCombineOp(new float[][]{{1, 2}, {3}}, null); }
        catch (IndexOutOfBoundsException e) { System.out.println(e.getClass().getName() + " " + e.getMessage()); }
        try { new BandCombineOp(new float[0][], null); }
        catch (ArrayIndexOutOfBoundsException e) { System.out.println("empty matrix"); }
        try { new BandCombineOp(null, null); }
        catch (NullPointerException e) { System.out.println("null matrix"); }
        try { new BandCombineOp(new float[][]{{1}, null}, null); }
        catch (NullPointerException e) { System.out.println("null row"); }
        try { gray.createCompatibleDestRaster(src); }
        catch (IllegalArgumentException e) { System.out.println("create " + e.getMessage()); }
        try { gray.filter(src, null); }
        catch (IllegalArgumentException e) { System.out.println("auto " + e.getMessage()); }
        try { op.filter(src, mono); }
        catch (IllegalArgumentException e) { System.out.println("rows " + e.getMessage()); }
        try { op.createCompatibleDestRaster(mono); }
        catch (IllegalArgumentException e) { System.out.println("columns " + e.getMessage()); }
        try { op.filter(mono, mono); }
        catch (IllegalArgumentException e) { System.out.println("columns first " + e.getMessage()); }
        try { op.getPoint2D(null, null); }
        catch (NullPointerException e) { System.out.println("null point"); }
        pixels(mono);
    }

    private static final class Swap implements BufferedImageOp {
        private final RasterOp op = new BandCombineOp(new float[][]{{0,0,1},{0,1,0},{1,0,0}}, null);

        public BufferedImage filter(BufferedImage src, BufferedImage dst) {
            if (src == dst) throw new ImagingOpException("same image");
            if (dst == null) dst = createCompatibleDestImage(src, null);
            op.filter(src.getRaster(), dst.getRaster());
            return dst;
        }
        public BufferedImage createCompatibleDestImage(BufferedImage src, ColorModel model) {
            return new BufferedImage(src.getWidth(), src.getHeight(), BufferedImage.TYPE_INT_RGB);
        }
        public Rectangle2D getBounds2D(BufferedImage src) { return op.getBounds2D(src.getRaster()); }
        public RenderingHints getRenderingHints() { return op.getRenderingHints(); }
        public Point2D getPoint2D(Point2D src, Point2D dst) { return op.getPoint2D(src, dst); }
    }

    public static void main(String[] args) {
        BufferedImageOp swap = new Swap();
        BufferedImage src = new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB);
        src.setRGB(0, 0, 0xff010203);
        BufferedImage out = swap.createCompatibleDestImage(src, null);
        System.out.println(swap.filter(src, out).getRGB(0, 0));
        System.out.println(swap.getBounds2D(src).getWidth());
        System.out.println(swap.getRenderingHints() == null);
        System.out.println(swap.getPoint2D(new Point2D.Double(2, 3), null).getY());
        try { swap.filter(src, src); }
        catch (ImagingOpException ex) { System.out.println(ex.getMessage()); }
        combine(BufferedImage.TYPE_3BYTE_BGR);
        combine(BufferedImage.TYPE_INT_RGB);
    }
}
