import java.awt.*;
import java.awt.image.*;

public class AwtContextsProbe {
    static final class Job extends PrintJob implements PrintGraphics {
        boolean ended;
        public PrintJob getPrintJob() { return this; }
        public Graphics getGraphics() { return null; }
        public Dimension getPageDimension() { return new Dimension(30, 40); }
        public int getPageResolution() { return 300; }
        public boolean lastPageFirst() { return false; }
        public void end() { ended = true; }
    }

    static final class Copy implements CompositeContext {
        boolean disposed;
        public void dispose() { disposed = true; }
        public void compose(Raster src, Raster dstIn, WritableRaster dstOut) {
            dstOut.setDataElements(0, 0, src);
        }
    }

    public static void main(String[] args) {
        PrintGraphics pg = new Job();
        PrintJob job = pg.getPrintJob();
        System.out.println(job.getPageDimension().width + ":" + job.getPageResolution());
        System.out.println(job.lastPageFirst() || job.getGraphics() != null);
        job.finalize();
        System.out.println(((Job) job).ended);

        Paint paint = new Color(10, 20, 30, 100);
        PaintContext tile = paint.createContext(null, null, null, null, null);
        ColorModel model = tile.getColorModel();
        Raster src = tile.getRaster(-2, 3, 4, 5);
        System.out.println(model == ColorModel.getRGBdefault());
        System.out.println(model.getRGB(src.getDataElements(3, 4, null)));
        WritableRaster dst = model.createCompatibleWritableRaster(4, 5);
        Composite copy = (a, b, hints) -> new Copy();
        CompositeContext ctx = copy.createContext(model, model, null);
        ctx.compose(src, dst, dst);
        ctx.dispose();
        System.out.println(((Copy) ctx).disposed);
        System.out.println(model.getRGB(dst.getDataElements(0, 0, null)));
        tile.dispose();
    }
}
