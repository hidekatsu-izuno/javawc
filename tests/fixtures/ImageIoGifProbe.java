import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.metadata.*;
import javax.imageio.stream.ImageOutputStream;
import java.nio.file.Files;

public class ImageIoGifProbe {
    static boolean interlaced(byte[] data) {
        int pos = 13;
        if ((data[10] & 128) != 0) pos += 6 << (data[10] & 7);
        while (data[pos] == 0x21) {
            pos += 2;
            while (data[pos] != 0) pos += 1 + (data[pos] & 255);
            pos++;
        }
        if (data[pos] != 0x2c) throw new AssertionError("missing descriptor");
        return (data[pos + 9] & 64) != 0;
    }

    static void passes(File file, int first, int count, boolean existing) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("gif").next();
        try (javax.imageio.stream.ImageInputStream in = ImageIO.createImageInputStream(file)) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceProgressivePasses(first, count);
            if (existing) {
                BufferedImage dest = new BufferedImage(8, 16, BufferedImage.TYPE_BYTE_INDEXED);
                for (int y = 0; y < 16; y++)
                    for (int x = 0; x < 8; x++) dest.getRaster().setSample(x, y, 0, 203);
                p.setDestination(dest);
                p.setSourceRegion(new java.awt.Rectangle(1, 1, 8, 12));
                p.setSourceSubsampling(2, 3, 0, 1);
                p.setDestinationOffset(new java.awt.Point(2, 3));
            }
            BufferedImage output = reader.read(0, p);
            int w = output.getWidth(), h = output.getHeight();
            System.out.println(first + "/" + count + "/" + existing + " "
                    + Arrays.hashCode(output.getRGB(0, 0, w, h, null, 0, w)));
        } finally { reader.dispose(); }
    }

    static class Metadata extends IIOMetadata {
        static final String GIF = "javax_imageio_gif_image_1.0";
        final String scans;
        final boolean flag;
        String width = "9";
        Metadata(String scans, boolean flag, boolean extra) {
            super(true, scans == null && !extra ? GIF : null, null,
                    extra ? new String[]{GIF} : null, extra ? new String[]{"unused"} : null);
            this.scans = scans;
            this.flag = flag;
        }
        public boolean isReadOnly() { return true; }
        public void reset() {}
        public void mergeTree(String name, org.w3c.dom.Node root) {}
        public org.w3c.dom.Node getAsTree(String name) {
            IIOMetadataNode root = new IIOMetadataNode(name);
            if (GIF.equals(name)) {
                IIOMetadataNode d = new IIOMetadataNode("ImageDescriptor");
                d.setAttribute("imageLeftPosition", "0");
                d.setAttribute("imageTopPosition", "0");
                d.setAttribute("imageWidth", width);
                d.setAttribute("imageHeight", "13");
                d.setAttribute("interlaceFlag", flag ? "TRUE" : "FALSE");
                root.appendChild(d);
            } else {
                IIOMetadataNode compression = new IIOMetadataNode("Compression");
                root.appendChild(compression);
                if (scans != null) {
                    IIOMetadataNode n = new IIOMetadataNode("NumProgressiveScans");
                    n.setAttribute("value", scans);
                    compression.appendChild(n);
                }
            }
            return root;
        }
    }

    static void metadata() throws Exception {
        boolean cache = ImageIO.getUseCache();
        ImageIO.setUseCache(false);
        BufferedImage image = new BufferedImage(9, 13, BufferedImage.TYPE_INT_RGB);
        ImageWriter writer = ImageIO.getImageWritersByFormatName("gif").next();
        try {
            Metadata invalid = new Metadata(null, true, false);
            invalid.width = "65536";
            for (int mode : new int[]{-1, 0, 1, 3}) {
                ImageWriteParam param = mode < 0 ? null : writer.getDefaultWriteParam();
                if (param != null) param.setProgressiveMode(mode);
                for (Metadata meta : new Metadata[]{new Metadata(null, false, false),
                        new Metadata(null, true, false), new Metadata("4", false, true),
                        new Metadata("1", false, false), new Metadata("4", false, false),
                        new Metadata("bad", false, false), new Metadata("", false, false),
                        invalid, null}) {
                    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                    try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
                        writer.setOutput(out);
                        writer.write(null, new IIOImage(image, null, meta), param);
                    }
                    if (param != null && param.getProgressiveMode() != mode)
                        throw new AssertionError("mutated write param");
                    System.out.println("metadata " + mode + " " + interlaced(bytes.toByteArray()));
                }
            }
        } finally { writer.dispose(); ImageIO.setUseCache(cache); }
    }

    static void explicit(int mode) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("gif").next();
        ImageWriteParam p = writer.getDefaultWriteParam();
        System.out.println(p.canWriteProgressive() + "/" + p.getProgressiveMode()
                + "/" + p.canWriteCompressed() + "/" + p.getCompressionMode()
                + "/" + Arrays.toString(p.getCompressionTypes()));
        try { p.setProgressiveMode(2); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("explicit rejected"); }
        try { p.setCompressionMode(0); throw new AssertionError(); }
        catch (UnsupportedOperationException expected) { System.out.println(expected.getMessage()); }
        p.setCompressionMode(2);
        System.out.println(p.getCompressionType());
        try {
            p.setCompressionType("lzw");
            System.out.println(p.getCompressionType());
        } catch (IllegalArgumentException expected) {
            System.out.println("lowercase rejected");
        }
        p.setCompressionType("LZW");
        System.out.println(p.getCompressionType() + "/" + p.isCompressionLossless() + "/"
                + p.getCompressionQuality() + "/" + Arrays.toString(p.getCompressionQualityValues()));
        p.setProgressiveMode(mode);
        BufferedImage image = new BufferedImage(9, 13, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < 13; y++)
            for (int x = 0; x < 9; x++) image.setRGB(x, y, (x * 13 + y) * 0x10203);
        File file = new File("mode" + mode + ".gif");
        try (ImageOutputStream out = ImageIO.createImageOutputStream(file)) {
            writer.setOutput(out);
            writer.write(null, new IIOImage(image, null, null), p);
        } finally { writer.dispose(); }
        read(file);
        for (int count = 1; count <= 4; count++) {
            passes(file, 0, count, false);
            passes(file, 0, count, true);
        }
    }

    static void read(File path) throws Exception {
        System.out.println("interlaced " + interlaced(Files.readAllBytes(path.toPath())));
        BufferedImage image = ImageIO.read(path);
        int w = image.getWidth(), h = image.getHeight();
        int[] pixels = image.getRGB(0, 0, w, h, null, 0, w);
        System.out.println(w + "x" + h + " " + Arrays.hashCode(pixels));
        if (pixels.length < 20) System.out.println(Arrays.toString(pixels));
    }

    static void save(BufferedImage image, String name) throws Exception {
        File file = new File(name + ".gif");
        System.out.println(ImageIO.write(image, "gif", file));
        read(file);
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            for (String arg : args) read(new File(arg));
            return;
        }
        System.out.println(Arrays.asList(ImageIO.getWriterFormatNames()).contains("GIF"));
        System.out.println(Arrays.asList(ImageIO.getWriterMIMETypes()).contains("image/gif"));
        System.out.println(Arrays.asList(ImageIO.getWriterFileSuffixes()).contains("gif"));
        metadata();
        for (int mode : new int[]{0, 1, 3}) explicit(mode);
        BufferedImage image = new BufferedImage(5, 7, BufferedImage.TYPE_INT_ARGB);
        save(image, "clear");
        int[] test = {0xff112233, 0x40123456, 0xfeffffff, 0xffabcdef, 0, 0xffff0000};
        image.setRGB(1, 1, 3, 2, test, 0, 3);
        save(image.getSubimage(1, 1, 3, 5), "alpha");
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        System.out.println(ImageIO.write(image, "GIF", out));
        System.out.println(out.toByteArray()[0]);
        BufferedImage rgb = new BufferedImage(53, 39, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < 39; y++)
            for (int x = 0; x < 53; x++)
                rgb.setRGB(x, y, 0xff000000 | (x * 0x12345 + y * 0x789ab));
        save(rgb, "colors");
        save(rgb.getSubimage(1, 2, 16, 16), "full");
        save(new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB), "black");
    }
}
