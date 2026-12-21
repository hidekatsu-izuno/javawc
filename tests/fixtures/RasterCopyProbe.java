import java.awt.Rectangle;
import java.awt.image.*;
import java.util.Arrays;

public final class RasterCopyProbe {
    private static void show(Raster raster) {
        int x = raster.getMinX(), y = raster.getMinY();
        System.out.println(raster.getBounds() + " " + raster.getSampleModelTranslateX() + ","
                + raster.getSampleModelTranslateY() + " " + (raster.getParent() != null) + " "
                + Arrays.toString(raster.getPixels(x, y, raster.getWidth(), raster.getHeight(), (int[])null)));
    }

    private static void check(int type) {
        BufferedImage image = new BufferedImage(5, 4, type);
        WritableRaster root = image.getRaster();
        int[] pixels = new int[20 * root.getNumBands()];
        for (int i = 0; i < pixels.length; i++) pixels[i] = 3 + 7 * i;
        root.setPixels(0, 0, 5, 4, pixels);
        WritableRaster moved = root.createWritableTranslatedChild(6, -3);
        WritableRaster child = moved.createWritableChild(7, -2, 3, 2, -2, 1, null);
        if (child.getWritableParent() != moved || child.getDataBuffer() != root.getDataBuffer()
                || child.getSampleModel() != root.getSampleModel()) throw new AssertionError();
        System.out.println("type " + type);
        show(child);
        int[] bands = new int[root.getNumBands()];
        for (int i = 0; i < bands.length; i++) bands[i] = i;
        Raster nested = child.createChild(-1, 2, 2, 1, 10, 20, bands);
        child.setSample(-1, 2, 0, 1);
        if (root.getSample(2, 2, 0) != 1 || nested.getSample(10, 20, 0) != 1) throw new AssertionError();
        show(nested);
        try {
            child.createWritableChild(-3, 1, 3, 2, 0, 0, null);
            throw new AssertionError();
        } catch (RasterFormatException expected) {}
        try {
            child.createCompatibleWritableRaster(0, 4);
            throw new AssertionError();
        } catch (RasterFormatException expected) {}

        WritableRaster dest = child.createCompatibleWritableRaster();
        show(dest);
        dest.setRect(child);
        show(dest);
        dest.setRect(3, -1, child);
        show(dest);
        dest.setRect(20, 20, child);
        show(dest);
        dest.setRect(2, -2, child);
        show(dest);
        dest.setRect(2, 0, child);
        show(dest);
        WritableRaster transfer = child.createCompatibleWritableRaster(-1, -2, 4, 3);
        transfer.setDataElements(2, -3, child);
        show(transfer);
        try {
            transfer.setDataElements(3, -3, child);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {}
        BufferedImage target = new BufferedImage(4, 3, type);
        WritableRenderedImage writable = target;
        writable.setData(child);
        show(target.getRaster());

        RenderedImage source = image;
        Rectangle bounds = new Rectangle(1, 1, 3, 2);
        Raster region = source.getData(bounds);
        WritableRaster dst = root.createCompatibleWritableRaster(bounds);
        if (source.copyData(dst) != dst || region.getDataBuffer() == root.getDataBuffer())
            throw new AssertionError();
        show(region);
        show(dst);
        show(source.copyData(null));
        BufferedImage sub = image.getSubimage(1, 1, 3, 2);
        Raster snapshot = sub.getData();
        show(snapshot);
        show(sub.copyData(null));
        int before = region.getSample(2, 2, 0);
        root.setSample(2, 2, 0, 0);
        if (region.getSample(2, 2, 0) != before || snapshot.getSample(1, 1, 0) != before)
            throw new AssertionError();
    }

    public static void main(String[] args) {
        for (int type = 1; type <= 13; type++) check(type);
        WritableRaster source = new BufferedImage(3, 2, BufferedImage.TYPE_3BYTE_BGR).getRaster();
        source.setPixels(0, 0, 3, 2, new int[]{1,2,3, 4,5,6, 7,8,9, 10,11,12, 13,14,15, 16,17,18});
        WritableRaster packed = new BufferedImage(4, 3, BufferedImage.TYPE_INT_RGB).getRaster();
        packed.setRect(1, 1, source);
        show(packed);
        packed.setRect(-1, 0, packed);
        show(packed);
    }
}
