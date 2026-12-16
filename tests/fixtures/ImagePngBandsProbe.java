import java.awt.Rectangle;
import java.awt.image.*;
import java.io.*;
import java.util.Arrays;
import java.util.Base64;
import javax.imageio.*;
import javax.imageio.stream.ImageOutputStream;

public class ImagePngBandsProbe {
    static void write(BufferedImage image, int[] bands, int mode) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
            writer.setOutput(out);
            ImageWriteParam p = writer.getDefaultWriteParam();
            p.setSourceBands(bands);
            p.setProgressiveMode(mode);
            p.setSourceRegion(new Rectangle(1, 0, 7, 5));
            p.setSourceSubsampling(2, 2, 0, 1);
            writer.write(null, new IIOImage(image, null, null), p);
        } finally { writer.dispose(); }
        byte[] data = bytes.toByteArray();
        Raster r = ImageIO.read(new ByteArrayInputStream(data)).getRaster();
        System.out.print(data[24] + "/" + data[25] + "/" + data[28] + " ");
        for (int b = 0; b < r.getNumBands(); b++) {
            for (int y = 0; y < r.getHeight(); y++)
                for (int x = 0; x < r.getWidth(); x++)
                    System.out.print(r.getSample(x, y, b) + ",");
            System.out.print(";");
        }
        System.out.println();
    }

    static void test(BufferedImage image) throws Exception {
        for (int y=0; y<7; y++) for (int x=0; x<10; x++)
            image.setRGB(x, y, ((x * 23 + y) << 24) | (x * 25 << 16) | (y * 37 << 8) | (x + y));
        image = image.getSubimage(1, 1, 8, 5);
        for (int[] bands : new int[][]{
                {0}, {1}, {2}, {3}, {2,0}, {1,0}, {0,3}, {2,1,0},
                {2,1,0,3}, {3,2,1,0}, {0,1,2,3,4}, {4}, {}}) {
            System.out.print(image.getType() + " " + Arrays.toString(bands) + " ");
            try { write(image, bands, bands.length % 2); }
            catch (RuntimeException e) {
                System.out.println(e.getClass().getName()
                        + (e.getClass() == RuntimeException.class ? " " + e.getMessage() : ""));
            }
        }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (int kind=1; kind<=13; kind++) test(new BufferedImage(10, 7, kind));
        // 10 by 7 gray-alpha PNGs with 8 and 16 bits per component.
        test(ImageIO.read(new ByteArrayInputStream(Base64.getDecoder().decode(
                "iVBORw0KGgoAAAANSUhEUgAAAAoAAAAHCAQAAACbpRToAAAADElEQVR4nGNgGHQAAACTAAHib6TYAAAAAElFTkSuQmCC"))));
        test(ImageIO.read(new ByteArrayInputStream(Base64.getDecoder().decode(
                "iVBORw0KGgoAAAANSUhEUgAAAAoAAAAHEAQAAADLNcirAAAADUlEQVR4nGNgGAV4AAABHwABi7oZOAAAAABJRU5ErkJggg=="))));
    }
}
