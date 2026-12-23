import java.awt.image.BufferedImage;
import java.io.*;
import javax.imageio.*;
import javax.imageio.metadata.*;
import javax.imageio.stream.*;
import org.w3c.dom.*;

public class ImagePngTextProbe {
    // RGB with post-IDAT text, gray, indexed, compressed limit, invalid zlib.
    static final String[] DATA = {
        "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",
    };

    static boolean limitReference;
    static void tree(Node n) {
        String name = n.getNodeName();
        if (name.endsWith("Entry") && (name.startsWith("Text") || name.contains("TXt") || name.startsWith("tEXt"))) {
            System.out.print(" " + name);
            NamedNodeMap attrs = n.getAttributes();
            for (int j = 0; j < attrs.getLength(); j++) {
                Node attr = attrs.item(j);
                String v = attr.getNodeValue();
                System.out.print(" " + attr.getNodeName() + "=");
                // Only the reference JVM receives this option. The fixture
                // uses one-byte ASCII samples for the two compressed limits.
                if (limitReference && v.length() > 262144) v = v.substring(0, 262144);
                if (v.length() < 80) System.out.print(v);
                else System.out.print(v.length() + "/" + v.hashCode());
            }
        }
        for (Node child = n.getFirstChild(); child != null; child = child.getNextSibling()) tree(child);
    }

    static IIOMetadata metadata(ImageReader r, byte[] bytes, boolean ignore) throws Exception {
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))) {
            r.setInput(in, false, ignore);
            return r.getImageMetadata(0);
        } finally { r.reset(); }
    }

    public static void main(String[] args) throws Exception {
        limitReference = args.length != 0 && args[0].equals("limit-reference");
        ImageIO.setUseCache(false);
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        for (int j = 0; j < DATA.length; j++) {
            byte[] bytes = java.util.Base64.getDecoder().decode(DATA[j]);
            for (boolean ignore : new boolean[]{false, true}) {
                System.out.print(j + "/" + ignore);
                IIOMetadata meta;
                try {
                    meta = metadata(reader, bytes, ignore);
                } catch (IIOException e) {
                    System.out.println(" IIOException");
                    continue;
                }
                for (String name : meta.getMetadataFormatNames()) tree(meta.getAsTree(name));
                System.out.println();
                if (ignore || j >= 4) continue;
                BufferedImage image = ImageIO.read(new ByteArrayInputStream(bytes));
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                try (ImageOutputStream stream = ImageIO.createImageOutputStream(out)) {
                    writer.setOutput(stream);
                    writer.write(null, new IIOImage(image, null, meta), null);
                }
                IIOMetadata copy = metadata(reader, out.toByteArray(), false);
                System.out.print("saved");
                tree(copy.getAsTree("javax_imageio_png_1.0"));
                System.out.println();
                meta.reset();
                System.out.print("reset");
                tree(meta.getAsTree("javax_imageio_png_1.0"));
                System.out.println();
            }
        }
        reader.dispose();
        writer.dispose();
    }
}
