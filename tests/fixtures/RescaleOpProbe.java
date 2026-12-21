import java.awt.RenderingHints;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;
import java.awt.image.BufferedImageOp;
import java.awt.image.Raster;
import java.awt.image.RasterOp;
import java.awt.image.RescaleOp;
import java.awt.image.WritableRaster;
import java.util.Arrays;

public class RescaleOpProbe {
    private static void pixels(Raster r) {
        System.out.println(r.getNumBands() + " " + r.getTransferType() + " "
                + Arrays.toString(r.getPixels(r.getMinX(), r.getMinY(),
                        r.getWidth(), r.getHeight(), (int[]) null)));
    }

    private static void bounds(Rectangle2D r) {
        System.out.println(r.getX() + " " + r.getY() + " " + r.getWidth() + " " + r.getHeight());
    }

    private static void describe(RescaleOp op) {
        System.out.println(op.getNumFactors() + " " + Arrays.toString(op.getScaleFactors(null))
                + " " + Arrays.toString(op.getOffsets(null)));
    }

    private static void accessors() {
        RenderingHints hints = new RenderingHints(RenderingHints.KEY_RENDERING,
                RenderingHints.VALUE_RENDER_QUALITY);
        float[] scales = {2f, 0.5f, -1f, 12f};
        float[] offsets = {-4f, 1.75f, 255f};
        RescaleOp op = new RescaleOp(scales, offsets, hints);
        scales[0] = 42;
        offsets[1] = 42;
        op.getScaleFactors(null)[1] = 9;
        op.getOffsets(null)[0] = 9;
        describe(op);
        for (int size : new int[]{0, 2, 3, 4}) {
            float[] out = new float[size];
            Arrays.fill(out, 77f);
            System.out.println((op.getScaleFactors(out) == out) + " " + Arrays.toString(out));
            System.out.println((op.getOffsets(out) == out) + " " + Arrays.toString(out));
        }
        describe(new RescaleOp(new float[]{2}, new float[]{-1, 4, 7}, null));
        describe(new RescaleOp(new float[0], new float[0], null));
        RasterOp ro = op;
        BufferedImageOp io = op;
        System.out.println((ro.getRenderingHints() == hints) + " " + (io.getRenderingHints() == hints));
        BufferedImage src = new BufferedImage(2, 2, BufferedImage.TYPE_INT_RGB);
        bounds(io.getBounds2D(src));
        bounds(ro.getBounds2D(src.getRaster().createWritableTranslatedChild(-4, 8)));
        Point2D p = new Point2D.Double(16777217, -0.5);
        Point2D q = io.getPoint2D(p, null);
        System.out.println((q instanceof Point2D.Float) + " " + (long) q.getX() + " " + q.getY());
        q = new Point2D.Double();
        System.out.println((ro.getPoint2D(p, q) == q) + " " + (long) q.getX() + " " + q.getY());
    }

    private static void check(BufferedImage src, RescaleOp op) {
        describe(op);
        BufferedImageOp io = op;
        RasterOp ro = op;
        pixels(io.filter(src, null).getRaster());
        BufferedImage dest = io.createCompatibleDestImage(src, src.getColorModel());
        System.out.println(io.filter(src, dest) == dest);
        pixels(dest.getRaster());
        // A three-factor operation on an alpha image is legal via
        // BufferedImageOp, but not via RasterOp on a four-band raster.
        if (src.getRaster().getNumBands() == 4 && op.getNumFactors() == 3) return;
        WritableRaster dst = ro.createCompatibleDestRaster(src.getRaster());
        System.out.println(ro.filter(src.getRaster(), dst) == dst);
        pixels(dst);
        pixels(ro.filter(src.getRaster(), null));
    }

    private static void run(int type, int... samples) {
        BufferedImage src = new BufferedImage(2, 2, type);
        WritableRaster raster = src.getRaster();
        raster.setPixels(0, 0, 2, 2, samples);
        System.out.println("type " + type);
        pixels(raster);
        RescaleOp single = new RescaleOp(1.5f, -2.75f, null);
        System.out.println(single.getRenderingHints() == null);
        check(src, single);
        if (raster.getNumBands() == 1) {
            check(src, new RescaleOp(-2f, 260.75f, null));
        } else {
            check(src, new RescaleOp(new float[]{2f, -0.5f, 0.25f},
                    new float[]{-1f, 30.5f, 10.75f}, null));
            if (raster.getNumBands() == 4) {
                check(src, new RescaleOp(new float[]{1f, 0f, 1f, -1f},
                        new float[]{0f, 128f, -1f, 255f}, null));
            }
        }
        pixels(raster);
        System.out.println(single.filter(src, src) == src);
        pixels(raster);
    }

    private static void translated() {
        BufferedImage rgb = new BufferedImage(2, 1, BufferedImage.TYPE_INT_RGB);
        WritableRaster src = rgb.getRaster().createWritableTranslatedChild(-5, 4);
        src.setPixels(-5, 4, 2, 1, new int[]{1, 2, 3, 4, 5, 6});
        WritableRaster dst = src.createCompatibleWritableRaster(7, -9, 2, 1);
        RescaleOp op = new RescaleOp(2.5f, -1f, null);
        pixels(op.filter(src, dst));
        pixels(op.filter(src, null));
        RescaleOp extremes = new RescaleOp(new float[]{Float.NaN,
                Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY}, new float[3], null);
        pixels(extremes.filter(src, dst));
    }

    private static void errors() {
        BufferedImage rgb = new BufferedImage(2, 2, BufferedImage.TYPE_INT_RGB);
        BufferedImage gray = new BufferedImage(2, 2, BufferedImage.TYPE_BYTE_GRAY);
        BufferedImage argb = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        BufferedImage indexed = new BufferedImage(2, 2, BufferedImage.TYPE_BYTE_INDEXED);
        BufferedImage wide = new BufferedImage(3, 2, BufferedImage.TYPE_INT_RGB);
        BufferedImage tall = new BufferedImage(2, 3, BufferedImage.TYPE_INT_RGB);
        RescaleOp two = new RescaleOp(new float[2], new float[2], null);
        RescaleOp three = new RescaleOp(new float[3], new float[3], null);
        RescaleOp single = new RescaleOp(1f, 1f, null);
        for (int i = 0; i < 12; i++) {
            try {
                switch (i) {
                    case 0: new RescaleOp(null, new float[1], null); break;
                    case 1: new RescaleOp(new float[1], null, null); break;
                    case 2: single.filter(indexed, null); break;
                    case 3: two.filter(rgb, null); break;
                    case 4: two.filter(rgb.getRaster(), null); break;
                    case 5: three.filter(argb.getRaster(), null); break;
                    case 6: single.filter(rgb, wide); break;
                    case 7: single.filter(rgb, tall); break;
                    case 8: single.filter(rgb.getRaster(), wide.getRaster()); break;
                    case 9: single.filter(rgb.getRaster(), gray.getRaster()); break;
                    case 10: single.getPoint2D(null, null); break;
                    case 11: single.filter((Raster) null, null); break;
                }
                throw new AssertionError("missing exception " + i);
            } catch (RuntimeException ex) {
                System.out.println(i + " " + ex.getClass().getName());
            }
        }
    }

    public static void main(String[] args) {
        accessors();
        translated();
        run(BufferedImage.TYPE_BYTE_GRAY, 0, 5, 128, 255);
        run(BufferedImage.TYPE_USHORT_GRAY, 0, 127, 32768, 65535);
        for (int type : new int[]{BufferedImage.TYPE_INT_RGB, BufferedImage.TYPE_3BYTE_BGR}) {
            run(type, 0,1,2, 11,29,37, 127,128,129, 253,254,255);
        }
        for (int type : new int[]{BufferedImage.TYPE_INT_ARGB, BufferedImage.TYPE_4BYTE_ABGR}) {
            run(type, 0,1,2,0, 11,29,37,49, 127,128,129,128, 253,254,255,255);
        }
        run(BufferedImage.TYPE_USHORT_565_RGB, 0,0,0, 3,5,7, 17,33,20, 31,63,31);
        errors();
    }
}
