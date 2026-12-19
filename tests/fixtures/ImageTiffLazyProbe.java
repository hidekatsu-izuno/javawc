import java.awt.Point;
import java.awt.Rectangle;
import java.awt.image.*;
import java.io.File;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

public class ImageTiffLazyProbe {
    private static void dump(Raster r) {
        int hash = 1;
        for (int y = 0; y < r.getHeight(); y++)
            for (int x = 0; x < r.getWidth(); x++)
                hash = hash * 31 + r.getSample(x + r.getMinX(), y + r.getMinY(), 0);
        System.out.println(r.getMinX() + "," + r.getMinY() + " " +
                r.getWidth() + "x" + r.getHeight() + " " + hash);
    }

    public static void main(String[] args) throws Exception {
        for (String file : args) {
            ImageReader reader = ImageIO.getImageReadersByFormatName("TIFF").next();
            try (ImageInputStream input = ImageIO.createImageInputStream(new File(file))) {
                reader.setInput(input);
                System.out.println(reader.isImageTiled(0) + " " + reader.getTileWidth(0) +
                        "x" + reader.getTileHeight(0));
                int lastX = (reader.getWidth(0) - 1) / reader.getTileWidth(0);
                int lastY = (reader.getHeight(0) - 1) / reader.getTileHeight(0);
                dump(reader.readTile(0, lastX, lastY).getRaster());
                try {
                    reader.readTile(0, lastX + 1, lastY);
                    throw new AssertionError("accepted a nonexistent tile");
                } catch (IllegalArgumentException expected) {}
                if (file.equals("Damaged.tif")) {
                    RenderedImage view = reader.readAsRenderedImage(0, null);
                    System.out.println(view.getColorModel().getPixelSize());
                    dump(view.getTile(lastX, lastY));
                    try {
                        view.getTile(0, 0);
                        throw new AssertionError("decoded a damaged tile");
                    } catch (RuntimeException e) {
                        System.out.println(e.getClass().getName() + " " + e.getCause().getClass().getName());
                    }
                    reader.dispose();
                    continue;
                }
                for (int n = 1; n <= 2; n++) {
                    ImageReadParam p = reader.getDefaultReadParam();
                    if (n == 2) {
                        p.setSourceSubsampling(3, 2, 1, 1);
                        p.setDestinationOffset(new Point(1, 2));
                    }
                    RenderedImage image = reader.readAsRenderedImage(0, n == 1 ? null : p);
                    p.setSourceSubsampling(1, 1, 0, 0);
                    SampleModel model = image.getSampleModel();
                    System.out.println(file + " " + (image instanceof BufferedImage) + " " +
                            image.getWidth() + "x" + image.getHeight() + " " +
                            image.getTileWidth() + "x" + image.getTileHeight() + " " +
                            image.getNumXTiles() + "x" + image.getNumYTiles() + " " +
                            model.getWidth() + "x" + model.getHeight() + " " +
                            image.getColorModel().getPixelSize());
                    dump(image.getTile(0, 0));
                    dump(image.getTile(image.getNumXTiles() - 1, image.getNumYTiles() - 1));
                    dump(image.getData(new Rectangle(2, 3, 8, 6)));
                    dump(image.getData());
                }
            }
            reader.dispose();
        }
    }
}
