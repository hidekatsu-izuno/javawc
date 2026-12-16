import java.awt.image.BufferedImage;
import java.awt.image.IndexColorModel;
import java.io.File;
import java.util.Arrays;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriter;
import javax.imageio.ImageWriteParam;
import javax.imageio.stream.ImageOutputStream;

public class ImageTiffPaletteProbe {
    static void show(BufferedImage image) {
        int w = image.getWidth(), h = image.getHeight();
        int hash = 1;
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++)
                hash = 31 * hash + image.getRaster().getSample(x, y, 0);
        System.out.print(image.getType() + " " + image.getColorModel().getPixelSize() + " ");
        if (image.getColorModel() instanceof IndexColorModel) {
            IndexColorModel map = (IndexColorModel) image.getColorModel();
            int colors = 1;
            for (int i = 0; i < map.getMapSize(); i++) colors = 31 * colors + map.getRGB(i);
            System.out.print(map.getMapSize() + " " + colors + " ");
        }
        System.out.println(hash + " " + Arrays.hashCode(image.getRGB(0, 0, w, h, null, 0, w)));
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (String name : args) {
            System.out.print(name + " ");
            if (name.startsWith("copy-")) {
                show(ImageIO.read(new File(name)));
                continue;
            }
            BufferedImage image = ImageIO.read(new File(name));
            show(image);
            File copy = new File("copy-" + name);
            BufferedImage view = image.getSubimage(3, 2, 47, 29);
            if (name.startsWith("Tile")) {
                ImageWriter writer = ImageIO.getImageWritersByFormatName("tiff").next();
                try (ImageOutputStream out = ImageIO.createImageOutputStream(copy)) {
                    writer.setOutput(out);
                    ImageWriteParam p = writer.getDefaultWriteParam();
                    p.setSourceBands(new int[]{0});
                    p.setSourceSubsampling(2, 1, 1, 0);
                    p.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
                    p.setTiling(16, 16, 0, 0);
                    p.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                    p.setCompressionType("Deflate");
                    writer.write(null, new IIOImage(view, null, null), p);
                } finally { writer.dispose(); }
            } else if (!ImageIO.write(view, "TIFF", copy)) {
                throw new AssertionError(name);
            }
            show(ImageIO.read(copy));
        }
    }
}
