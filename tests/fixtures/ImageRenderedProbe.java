import java.awt.Rectangle;
import java.awt.image.*;
import java.io.*;
import java.util.Vector;
import javax.imageio.*;
import javax.imageio.stream.*;

public class ImageRenderedProbe implements RenderedImage {
    private final BufferedImage pixels;
    private final int x, y;
    private boolean tiled;

    ImageRenderedProbe(int kind, int x, int y) {
        this.x = x;
        this.y = y;
        pixels = new BufferedImage(9, 10, kind).getSubimage(1, 2, 6, 5);
        for (int row = 0; row < getHeight(); row++)
            for (int col = 0; col < getWidth(); col++)
                pixels.setRGB(col, row, 0xff000000 | ((row + col) % 2 == 0 ? 0xffffff : 0));
    }

    public ColorModel getColorModel() { return pixels.getColorModel(); }
    public SampleModel getSampleModel() { return pixels.getSampleModel(); }
    public int getWidth() { return pixels.getWidth(); }
    public int getHeight() { return pixels.getHeight(); }
    public int getMinX() { return x; }
    public int getMinY() { return y; }
    public int getMinTileX() { return 0; }
    public int getMinTileY() { return 0; }
    public int getTileWidth() { return tiled ? 3 : getWidth(); }
    public int getTileHeight() { return getHeight(); }
    public int getTileGridXOffset() { return x; }
    public int getTileGridYOffset() { return y; }
    public int getNumXTiles() { return tiled ? 2 : 1; }
    public int getNumYTiles() { return 1; }
    public Raster getTile(int tx, int ty) {
        if (tiled) return pixels.getSubimage(tx * 3, 0, 3, 5).getRaster().createTranslatedChild(x + tx * 3, y);
        return pixels.getRaster().createTranslatedChild(x, y);
    }
    public Raster getData() { return getData(new Rectangle(x, y, getWidth(), getHeight())); }
    public Raster getData(Rectangle r) {
        // A subimage's getData() can retain the parent sample model's bounds.
        // Supply an independent, exactly sized raster on every reference JDK.
        BufferedImage copy = new BufferedImage(r.width, r.height, pixels.getType());
        for (int row = 0; row < r.height; row++)
            for (int col = 0; col < r.width; col++)
                copy.setRGB(col, row, pixels.getRGB(r.x - x + col, r.y - y + row));
        return copy.getRaster().createTranslatedChild(r.x, r.y);
    }
    public WritableRaster copyData(WritableRaster target) { throw new UnsupportedOperationException(); }
    public Object getProperty(String name) { return java.awt.Image.UndefinedProperty; }
    public String[] getPropertyNames() { return null; }
    public Vector<RenderedImage> getSources() { return null; }

    private void region(boolean normalized) throws Exception {
        Rectangle requested = x == 3 ? new Rectangle(1, 0, 6, 2) : new Rectangle(0, 1, 4, 4);
        Rectangle local = x == 3 ? new Rectangle(0, 3, 4, 2) : new Rectangle(2, 0, 4, 3);
        Rectangle selected = normalized ? local : requested;
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream output = ImageIO.createImageOutputStream(bytes)) {
            writer.setOutput(output);
            ImageWriteParam params = writer.getDefaultWriteParam();
            params.setSourceRegion(selected);
            params.setSourceSubsampling(2, 1, 1, 0);
            writer.write(null, new IIOImage(normalized ? pixels : this, null, null), params);
            Rectangle after = params.getSourceRegion();
            if (after.x != selected.x || after.y != selected.y || after.width != selected.width
                    || after.height != selected.height) throw new AssertionError("modified region");
        } finally {
            writer.dispose();
        }
        BufferedImage result = ImageIO.read(new ByteArrayInputStream(bytes.toByteArray()));
        if (result.getWidth() != 2 || result.getHeight() != local.height) throw new AssertionError("size");
        for (int row = 0; row < local.height; row++)
            for (int col = 0; col < 2; col++)
                if (result.getRGB(col, row) != pixels.getRGB(local.x + 1 + col * 2, local.y + row))
                    throw new AssertionError("subsampled pixel");
        System.out.println("region " + x + " " + result.getWidth() + "x" + result.getHeight());
    }

    private void roundTrip(String format, boolean explicit, String mode) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        boolean wrapped = !mode.equals("generate") && !mode.equals("read");
        RenderedImage source = this;
        if (mode.equals("normalized")) {
            BufferedImage dense = new BufferedImage(getWidth(), getHeight(), pixels.getType());
            for (int row = 0; row < getHeight(); row++)
                for (int col = 0; col < getWidth(); col++)
                    dense.setRGB(col, row, pixels.getRGB(col, row));
            source = dense;
        }
        File file = new File("render-" + pixels.getType() + "." + format);
        System.out.print(format + " " + explicit + " ");
        if (!wrapped) {
            if (mode.equals("generate") && !ImageIO.write(pixels, format, file))
                throw new AssertionError("writer");
        } else if (explicit) {
            ImageWriter writer = ImageIO.getImageWritersByFormatName(format).next();
            try (ImageOutputStream output = ImageIO.createImageOutputStream(bytes)) {
                writer.setOutput(output);
                writer.write(source);
            } finally {
                writer.dispose();
            }
        } else if (!ImageIO.write(source, format, bytes)) {
            System.out.println("unsupported");
            return;
        }
        ImageReader reader = ImageIO.getImageReadersByFormatName(format).next();
        try (ImageInputStream input = ImageIO.createImageInputStream(
                wrapped ? new ByteArrayInputStream(bytes.toByteArray()) : file)) {
            reader.setInput(input);
            ImageReadParam params = reader.getDefaultReadParam();
            if (!wrapped && explicit) params.setSourceRegion(new Rectangle(1, 1, 4, 3));
            RenderedImage out = reader.readAsRenderedImage(0, params);
            Raster data = out.getData();
            ColorModel colors = out.getColorModel();
            int hash = 1;
            for (int row = 0; row < out.getHeight(); row++)
                for (int col = 0; col < out.getWidth(); col++)
                    hash = hash * 31 + colors.getRGB(data.getDataElements(col, row, null));
            if (wrapped && !format.equals("jpeg")) {
                if (data.getWidth() != getWidth() || data.getHeight() != getHeight())
                    throw new AssertionError("visible dimensions");
                for (int row = 0; row < getHeight(); row++)
                    for (int col = 0; col < getWidth(); col++)
                        if (colors.getRGB(data.getDataElements(col, row, null)) != pixels.getRGB(col, row))
                            throw new AssertionError("pixel " + col + "," + row);
            }
            System.out.println(data.getWidth() + "x" + data.getHeight() + " " + hash);
            if (!wrapped && explicit && format.equals("tiff")) {
                BufferedImage destination = new BufferedImage(10, 9, pixels.getType());
                params.setDestination(destination);
                params.setSourceSubsampling(2, 2, 1, 0);
                RenderedImage sampled = reader.readAsRenderedImage(0, params);
                Raster raster = sampled.getData();
                Rectangle region = params.getSourceRegion();
                System.out.println("tiff sample " + sampled.getWidth() + "x" + sampled.getHeight()
                        + " " + raster.getSample(0, 0, 0) + " " + raster.getSample(2, 1, 0)
                        + " " + region.x + " " + region.width + " " + (destination == params.getDestination()));
            }
        } finally {
            reader.dispose();
        }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        boolean wrapped = !args[0].equals("generate") && !args[0].equals("read");
        for (int kind = 1; kind <= 13; kind++) {
            for (int offset : wrapped ? new int[]{0, 3, -2} : new int[]{0, 3}) {
                ImageRenderedProbe image = new ImageRenderedProbe(kind, offset, -offset);
                image.tiled = offset == -2;
                ImageTypeSpecifier type = offset == 0 ? ImageTypeSpecifier.createFromRenderedImage(image)
                        : new ImageTypeSpecifier(image);
                System.out.println(kind + " " + offset + " " + type.getBufferedImageType()
                        + " " + type.getNumBands() + " " + type.getNumComponents());
                if (kind != 1 && kind != 5 && kind != 6 && kind != 10 && kind != 12 && kind != 13) continue;
                if (!wrapped && offset != 0) continue;
                if (wrapped && offset != 0 && !args[0].equals("diagnostic")) image.region(args[0].equals("normalized"));
                for (int f = 1; f < args.length; f++) {
                    String format = args[f];
                    if (format.equals("wbmp") && kind != 12) continue;
                    if ((format.equals("bmp") || format.equals("jpeg")) && kind == 6) continue;
                    for (boolean explicit : new boolean[]{false, true}) {
                        if (args[0].equals("diagnostic")) {
                            try { image.roundTrip(format, explicit, args[0]); }
                            catch (AssertionError failure) { System.out.println(failure.getMessage()); }
                            catch (Exception failure) { System.out.println(failure.getClass().getName()); }
                        } else {
                            image.roundTrip(format, explicit, args[0]);
                        }
                    }
                }
            }
        }
    }
}
