import java.awt.RenderingHints;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;
import java.awt.image.BufferedImageOp;
import java.awt.image.ByteLookupTable;
import java.awt.image.LookupOp;
import java.awt.image.LookupTable;
import java.awt.image.Raster;
import java.awt.image.RasterOp;
import java.awt.image.ShortLookupTable;
import java.awt.image.WritableRaster;
import java.util.Arrays;

public class LookupOpProbe {
    private static BufferedImage image(int type, int... data) {
        BufferedImage img = new BufferedImage(2, 2, type);
        img.getRaster().setPixels(0, 0, 2, 2, data);
        return img;
    }

    private static void show(Raster r) {
        System.out.println(r.getNumBands() + " " + r.getTransferType() + " "
                + Arrays.toString(r.getPixels(0, 0, 2, 2, (int[]) null)));
    }

    private static void bounds(Rectangle2D b) {
        System.out.println(b.getX() + " " + b.getY() + " " + b.getWidth() + " " + b.getHeight());
    }

    private static void metadata(BufferedImage rgb, LookupTable table) {
        RenderingHints hints = new RenderingHints(RenderingHints.KEY_RENDERING,
                RenderingHints.VALUE_RENDER_SPEED);
        LookupOp lookup = new LookupOp(table, hints);
        RasterOp ro = lookup;
        BufferedImageOp io = lookup;
        System.out.println((lookup.getTable() == table) + " " + (ro.getRenderingHints() == hints)
                + " " + (io.getRenderingHints() == hints));
        bounds(io.getBounds2D(rgb));
        bounds(ro.getBounds2D(rgb.getRaster().createWritableTranslatedChild(-3, 7)));
        Point2D source = new Point2D.Double(16777217, 0.25);
        Point2D copy = ro.getPoint2D(source, null);
        System.out.println((copy instanceof Point2D.Float) + " " + (long) copy.getX() + " " + copy.getY());
        Point2D dest = new Point2D.Double();
        System.out.println((io.getPoint2D(source, dest) == dest) + " "
                + (long) dest.getX() + " " + dest.getY());
        show(ro.createCompatibleDestRaster(rgb.getRaster()));
        show(io.createCompatibleDestImage(rgb, null).getRaster());
        show(io.createCompatibleDestImage(rgb, rgb.getColorModel()).getRaster());
    }

    private static void both(String label, BufferedImage src, LookupTable table) {
        System.out.println(label);
        LookupOp lookup = new LookupOp(table, null);
        BufferedImageOp io = lookup;
        RasterOp ro = lookup;
        System.out.println(lookup.getRenderingHints() == null);
        show(ro.filter(src.getRaster(), null));
        WritableRaster raster = ro.createCompatibleDestRaster(src.getRaster());
        System.out.println(ro.filter(src.getRaster(), raster) == raster);
        show(raster);
        show(io.filter(src, null).getRaster());
        BufferedImage dst = io.createCompatibleDestImage(src, null);
        System.out.println(dst.getType());
        System.out.println(io.filter(src, dst) == dst);
        show(dst.getRaster());
        show(src.getRaster());
    }

    private static void argb(BufferedImage src, LookupTable table) {
        BufferedImageOp op = new LookupOp(table, null);
        BufferedImage dst = image(BufferedImage.TYPE_INT_ARGB,
                0,0,0,17, 0,0,0,18, 0,0,0,19, 0,0,0,20);
        System.out.println("ARGB rows " + table.getNumComponents());
        try {
            show(op.filter(src, null).getRaster());
            System.out.println(op.filter(src, dst) == dst);
            show(dst.getRaster());
        } catch (RuntimeException ex) {
            // Some JDKs reject the three-row, four-band combination.
            System.out.println(ex.getClass().getName());
        }
    }

    private static void invalid(BufferedImage src, LookupTable table) {
        BufferedImageOp io = new LookupOp(table, null);
        RasterOp ro = new LookupOp(table, null);
        BufferedImage gray = new BufferedImage(2, 2, BufferedImage.TYPE_BYTE_GRAY);
        BufferedImage wide = new BufferedImage(3, 2, BufferedImage.TYPE_INT_RGB);
        BufferedImage tall = new BufferedImage(2, 3, BufferedImage.TYPE_INT_RGB);
        BufferedImage indexed = new BufferedImage(2, 2, BufferedImage.TYPE_BYTE_INDEXED);
        LookupOp two = new LookupOp(new ByteLookupTable(0, new byte[2][256]), null);
        LookupOp offset = new LookupOp(new ByteLookupTable(9, new byte[256]), null);
        for (int i = 0; i < 10; i++) {
            try {
                switch (i) {
                    case 0: io.filter(indexed, null); break;
                    case 1: two.filter(src, null); break;
                    case 2: two.filter(src.getRaster(), null); break;
                    case 3: io.filter(src, wide); break;
                    case 4: io.filter(src, tall); break;
                    case 5: ro.filter(src.getRaster(), wide.getRaster()); break;
                    case 6: ro.filter(src.getRaster(), gray.getRaster()); break;
                    case 7: offset.filter(src.getRaster(), null); break;
                    case 8: new LookupOp(null, null); break;
                    case 9: ro.getPoint2D(null, null); break;
                }
                throw new AssertionError("missing exception " + i);
            } catch (RuntimeException ex) {
                System.out.println(i + " " + ex.getClass().getName());
            }
        }
    }

    private static final class Shift extends LookupTable {
        Shift() { super(0, 1); }
        public int[] lookupPixel(int[] src, int[] dst) {
            if (dst == null) dst = new int[src.length];
            for (int i = 0; i < src.length; i++) dst[i] = (src[i] + 17) & 255;
            return dst;
        }
    }

    public static void main(String[] args) {
        byte[] inverse = new byte[256];
        byte[][] rgbTable = new byte[3][256];
        byte[][] rgbaTable = new byte[4][256];
        for (int i = 0; i < 256; i++) {
            inverse[i] = (byte)(255 - i);
            rgbTable[0][i] = (byte)(i + 5);
            rgbTable[1][i] = (byte)(i / 2);
            rgbTable[2][i] = inverse[i];
            for (int b = 0; b < 3; b++) rgbaTable[b][i] = rgbTable[b][i];
            rgbaTable[3][i] = (byte)(i ^ 127);
        }
        ByteLookupTable one = new ByteLookupTable(0, inverse);
        ByteLookupTable three = new ByteLookupTable(0, rgbTable);
        BufferedImage rgb = image(BufferedImage.TYPE_3BYTE_BGR,
                0,1,2, 10,20,30, 123,128,140, 251,254,255);
        metadata(rgb, one);
        both("RGB shared", rgb, one);
        both("RGB separate", rgb, three);
        BufferedImage gray = image(BufferedImage.TYPE_BYTE_GRAY, 10,11,12,13);
        both("custom gray", gray, new Shift());
        both("packed RGB", image(BufferedImage.TYPE_INT_RGB,
                0,1,2, 10,20,30, 123,128,140, 251,254,255), three);
        both("gray offset", gray, new ByteLookupTable(10, new byte[]{0,100,-128,-1}));
        ShortLookupTable shorts = new ShortLookupTable(10, new short[]{12,1024,-32768,-1});
        both("gray short", image(BufferedImage.TYPE_USHORT_GRAY, 10,11,12,13), shorts);
        both("byte to short", gray, shorts);
        BufferedImage argb = image(BufferedImage.TYPE_INT_ARGB,
                0,1,2,3, 32,64,96,128, 128,129,130,131, 252,253,254,255);
        argb(argb, one);
        argb(argb, three);
        argb(argb, new ByteLookupTable(0, rgbaTable));
        show(((RasterOp) new LookupOp(one, null)).filter(argb.getRaster(), null));
        show(((RasterOp) new LookupOp(new ByteLookupTable(0, rgbaTable), null))
                .filter(argb.getRaster(), null));
        both("packed BGR", image(BufferedImage.TYPE_INT_BGR,
                0,1,2, 10,20,30, 123,128,140, 251,254,255), three);
        invalid(rgb, one);
    }
}
