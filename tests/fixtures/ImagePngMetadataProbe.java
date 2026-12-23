import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import javax.imageio.*;
import javax.imageio.metadata.*;
import javax.imageio.stream.ImageOutputStream;
import org.w3c.dom.Node;

public class ImagePngMetadataProbe {
    static class Metadata extends IIOMetadata {
        static final String PNG = "javax_imageio_png_1.0";
        final String scans;
        String requested;

        Metadata(int format, String scans) {
            super(format != 3, format == 1 || format == 3 ? PNG : null, null,
                    format == 2 ? new String[]{PNG} : null,
                    format == 2 ? new String[]{"unused"} : null);
            this.scans = scans;
        }

        public boolean isReadOnly() { return true; }
        public void reset() {}
        public void mergeTree(String name, Node root) {}
        public Node getAsTree(String name) {
            requested = name;
            IIOMetadataNode root = new IIOMetadataNode(name);
            if (PNG.equals(name)) {
                IIOMetadataNode header = new IIOMetadataNode("IHDR");
                header.setAttribute("width", "9");
                header.setAttribute("height", "13");
                header.setAttribute("bitDepth", "8");
                header.setAttribute("colorType", "RGB");
                header.setAttribute("compressionMethod", "deflate");
                header.setAttribute("filterMethod", "adaptive");
                header.setAttribute("interlaceMethod", "adam7");
                root.appendChild(header);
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

    static void tree(Node node) {
        System.out.print(" " + node.getNodeName());
        org.w3c.dom.NamedNodeMap attrs = node.getAttributes();
        for (int i = 0; i < attrs.getLength(); i++) {
            Node item = attrs.item(i);
            System.out.print(" " + item.getNodeName() + "=" + item.getNodeValue());
        }
        for (Node child = node.getFirstChild(); child != null; child = child.getNextSibling())
            tree(child);
    }

    static int verified;
    static void chunks(byte[] copy, BufferedImage verify) throws Exception {
        for (int i = 8; i + 12 <= copy.length;) {
            int size = 0;
            for (int k = 0; k < 4; k++) size = (size << 8) | (copy[i+k] & 255);
            if (size < 0 || size > copy.length - i - 12)
                throw new AssertionError("invalid PNG chunk length " + size);
            if (copy[i+4]=='p' && copy[i+5]=='H' && copy[i+6]=='Y' && copy[i+7]=='s') {
                if (size != 9) throw new AssertionError("pHYs length");
                for (int k = 0; k < size; k++) System.out.print(" " + (copy[i+8+k] & 255));
            }
            if (copy[i+4]=='t' && copy[i+5]=='R' && copy[i+6]=='N' && copy[i+7]=='S') {
                if (verify != null) throw new AssertionError("incompatible tRNS");
                System.out.print(" tRNS");
                for (int k = 0; k < size; k++) System.out.print(" " + (copy[i+8+k] & 255));
            }
            i += size + 12;
        }
        System.out.println();
        if (verify != null) {
            BufferedImage saved = ImageIO.read(new java.io.ByteArrayInputStream(copy));
            if (saved.getWidth() != verify.getWidth() || saved.getHeight() != verify.getHeight()
                    || saved.getColorModel().hasAlpha() != verify.getColorModel().hasAlpha())
                throw new AssertionError("image layout changed");
            for (int y = 0; y < saved.getHeight(); y++)
                for (int x = 0; x < saved.getWidth(); x++)
                    if (saved.getRGB(x, y) != verify.getRGB(x, y))
                        throw new AssertionError("changed pixel");
            verified++;
        }
    }

    static void copy(ImageWriter writer, boolean incompatible) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        IIOMetadata previous = null;
        // Indexed PNGs (1/2/4/8 bits), gray and RGB color keys (8/16 bits),
        // then gray, gray-alpha, RGB and RGBA with physical pixel dimensions.
        String[] inputsWithChunks = {
            // Mixed opaque and transparent colors, eight pixels in repeated index order.
            "iVBORw0KGgoAAAANSUhEUgAAAAgAAAABAQMAAADZzn0AAAAABlBMVEUyMzQ1NjdmHKHIAAAAAnRSTlP/AOW3MEoAAAAKSURBVHicYwgFAABXAFY/Qx9MAAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAgAAAABAgMAAACebgfQAAAADFBMVEUyMzQ1Njc4OTo7PD2PgKyEAAAABHRSTlP/AP9/PgjxtAAAAAtJREFUeJxjkJYGAABUADcweG97AAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAgAAAABBAMAAAARLvJwAAAADFBMVEUyMzQ1Njc4OTo7PD2PgKyEAAAABHRSTlP/AP9/PgjxtAAAAA1JREFUeJxjYFRmVAYAAJcASRyhGnkAAAAASUVORK5CYII=",
            "iVBORw0KGgoAAAANSUhEUgAAAAgAAAABCAMAAADU3h9xAAAADFBMVEUyMzQ1Njc4OTo7PD2PgKyEAAAABHRSTlP/AP9/PgjxtAAAAA5JREFUeJxjYGBkYgZhAAA1AA1pHn1ZAAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABAQMAAAAl21bKAAAABlBMVEUAAQIDBAUkTtcmAAAACklEQVR4nGNgAAAAAgABSK+kcQAAAABJRU5ErkJggg==",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABAgMAAABieywaAAAACVBMVEUAAQIDBAUGBwjZi75sAAAAAnRSTlMAf7YpoZUAAAAKSURBVHicY2AAAAACAAFIr6RxAAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABBAMAAADtO9m6AAAAD1BMVEUAAQIDBAUGBwgJCgsMDQ44sYM0AAAAA3RSTlP/ACEIh+BtAAAACklEQVR4nGNgAAAAAgABSK+kcQAAAABJRU5ErkJggg==",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAMAAAAoyzS7AAAABlBMVEUAAQIDBAUkTtcmAAAAAXRSTlN/gFy0ywAAAApJREFUeJxjYAAAAAIAAUivpHEAAAAASUVORK5CYII=",
            // 17 entries round up to 256. Explicit trailing alpha 255 is retained.
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAMAAAAoyzS7AAAAM1BMVEXNzs/Q0dLT1NXW19jZ2tvc3d7f4OHi4+Tl5ufo6err7O3u7/Dx8vP09fb3+Pn6+/z9/v/2PcBzAAAAA3RSTlMA//9EUNYhAAAACklEQVR4nGMQAAAAEgARpVbHTgAAAABJRU5ErkJggg==",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAAAnRSTlMASXmTNAwAAAAKSURBVHicY2AAAAACAAFIr6RxAAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAABnRSTlMAFAAoADzi910MAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABEAIAAADA54+dAAAABnRSTlMBAgMEBQZektEWAAAAC0lEQVR4nGNgAAMAAAcAAbKGrPQAAAAASUVORK5CYII=",
            "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABEAAAAABq7kcWAAAAAnRSTlMHCDcJ080AAAALSURBVHicY2BgAAAAAwABuK06YwAAAABJRU5ErkJggg==",
            "iVBORw0KGgoAAAANSUhEUgAAAAQAAAABCAAAAADcV1ARAAAACXBIWXMAAAPoAAAH0ADS6nbaAAAADUlEQVR4nGPgNzjwHwADUAH/9ZfjEAAAAABJRU5ErkJggg==",
            "iVBORw0KGgoAAAANSUhEUgAAAAQAAAABCAQAAABTNcdGAAAACXBIWXMAAAPoAAAH0AGl7UZMAAAAEUlEQVR4nGNgZGJmYWVj5wAAAIEAJZh10J8AAAAASUVORK5CYII=",
            "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAIAAABV+fA3AAAACXBIWXMAAAu4AAAXcAEorR9FAAAAOklEQVR4nG3NsQ0AIAwDwV8lDJrA5AYllK4sXeEHrY1OvAVlUAspoTZedRJ5rbny2iGvP+S1Q14ndAHxcEwk2aC/FAAAAABJRU5ErkJggg==",
            "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAIAAAEi/sChAAAACXBIWXMAAAAFAAAAAwDmguRCAAAAV0lEQVR4nF2OwQ3AIAwDvQoZFMLk7qVQCfpApwPHQXJopOQu6NlwzaaQ1eUEvJWNxAmIwzW5plFjl2x4VumGg6kPq6xqooQ8vrYTZ4V+/rLiub50+lnzALBKTCQcpvEsAAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAYAAADam2dgAAAACXBIWXMAAA7EAAAdhwFQHw/0AAAAP0lEQVR4nH3OwQkAIBADwW1FC1Wv8hhBfeY3sBAC6iw0qjFNmZjLLFMmxKhq46ykaMqEGO8VUvxXYrxXSPFd2ePpZToHqMecAAAAAElFTkSuQmCC",
            "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAYAAAGtnFf2AAAACXBIWXMAAAADAAAABQBmgaDZAAAAYklEQVR4nG2OyRHAMAgDt5W4UB+VE0mZ+JH44QHWEgiqwZhAddLVugwL1aG66Jpn/vVCJDO0NHr/2iPHlKb+YDeS+wi7kcyX2M17xEOCCNhumBWOK7cTcIJe+0RrCcIJfrffd7RlOpFACcwAAAAASUVORK5CYII=",
        };
        String[] inputs = new String[ImagePngWideProbe.DATA.length + inputsWithChunks.length];
        System.arraycopy(ImagePngWideProbe.DATA, 0, inputs, 0, ImagePngWideProbe.DATA.length);
        System.arraycopy(inputsWithChunks, 0, inputs, ImagePngWideProbe.DATA.length, inputsWithChunks.length);
        for (String data : inputs) {
            byte[] png = java.util.Base64.getDecoder().decode(data);
            try (javax.imageio.stream.ImageInputStream in = ImageIO.createImageInputStream(
                    new java.io.ByteArrayInputStream(png))) {
                reader.setInput(in);
                if (reader.getStreamMetadata() != null) throw new AssertionError();
                IIOMetadata meta = reader.getImageMetadata(0);
                if (meta == previous || meta != reader.getImageMetadata(0)) throw new AssertionError();
                previous = meta;
                try {
                    reader.getImageMetadata(1);
                    throw new AssertionError("cached metadata bypassed index validation");
                } catch (IndexOutOfBoundsException expected) {}
                try {
                    meta.getAsTree("unknown");
                    throw new AssertionError("unsupported format");
                } catch (IllegalArgumentException expected) {}
                // Verify both trees after the compressed input is released.
                boolean mixed = png[25] == 3 && reader.getWidth(0) == 8;
                BufferedImage image = png[24] == 8 || mixed ? reader.read(0) : null;
                reader.reset();
                Node detached = meta.getAsTree(Metadata.PNG);
                ((IIOMetadataNode)detached.getFirstChild()).setAttribute("width", "123");
                System.out.print("metadata " + meta.isReadOnly());
                for (String name : meta.getMetadataFormatNames()) tree(meta.getAsTree(name));
                System.out.println();
                Node next = detached.getFirstChild().getNextSibling();
                boolean key = next != null && (png[25] == 0 || png[25] == 2) && "tRNS".equals(next.getNodeName());
                if (key) {
                    for (int kind : new int[]{BufferedImage.TYPE_BYTE_GRAY, BufferedImage.TYPE_INT_RGB,
                                              BufferedImage.TYPE_INT_ARGB}) {
                        boolean conflict = kind == BufferedImage.TYPE_INT_ARGB
                                || (kind == BufferedImage.TYPE_BYTE_GRAY && png[25] == 2);
                        if (conflict != incompatible) continue;
                        BufferedImage target = new BufferedImage(2, 2, kind);
                        if (kind == BufferedImage.TYPE_INT_ARGB) target.setRGB(0, 1, 0x7f123456);
                        ByteArrayOutputStream out = new ByteArrayOutputStream();
                        try (ImageOutputStream stream = ImageIO.createImageOutputStream(out)) {
                            writer.setOutput(stream);
                            writer.write(null, new IIOImage(target, null, meta), null);
                        }
                        System.out.print("key " + png[24] + " " + png[25] + " " + kind);
                        chunks(out.toByteArray(), incompatible ? target : null);
                    }
                }
                // OpenJDK 11+ expands color keys to alpha on read. Writing
                // the original key to that image triggers the incompatible case.
                if (image != null && (key && image.getColorModel().hasAlpha()) == incompatible) {
                    for (int mode : new int[]{-1, 0, 1, 3}) {
                        ImageWriteParam param = mode < 0 ? null : writer.getDefaultWriteParam();
                        if (param != null) param.setProgressiveMode(mode);
                        ByteArrayOutputStream out = new ByteArrayOutputStream();
                        try (ImageOutputStream stream = ImageIO.createImageOutputStream(out)) {
                            writer.setOutput(stream);
                            writer.write(null, new IIOImage(image, null, meta), param);
                        }
                        byte[] copy = out.toByteArray();
                        System.out.print("copy " + png[28] + " " + mode + " " + copy[28]);
                        chunks(copy, incompatible ? image : null);
                        if (mixed) {
                            BufferedImage saved = ImageIO.read(new java.io.ByteArrayInputStream(copy));
                            System.out.print("palette " + png[24] + " " + mode);
                            for (int x = 0; x < 8; x++) {
                                System.out.print(" " + saved.getRaster().getSample(x, 0, 0));
                                System.out.print("=" + saved.getRGB(x, 0));
                            }
                            System.out.println();
                        }
                    }
                }
                meta.reset();
                if (meta.getAsTree(Metadata.PNG).getFirstChild() != null)
                    throw new AssertionError("stale header");
            }
            try (javax.imageio.stream.ImageInputStream in = ImageIO.createImageInputStream(
                    new java.io.ByteArrayInputStream(png))) {
                reader.setInput(in, false, true);
                Node n = reader.getImageMetadata(0).getAsTree(Metadata.PNG);
                System.out.print("ignored");
                for (Node child = n.getFirstChild(); child != null; child = child.getNextSibling())
                    System.out.print(" " + child.getNodeName());
                System.out.println();
                reader.reset();
            }
        }
        reader.dispose();
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        BufferedImage image = new BufferedImage(9, 13, BufferedImage.TYPE_INT_RGB);
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        try {
            for (int mode : new int[]{-1, 0, 1, 3}) {
                ImageWriteParam param = mode < 0 ? null : writer.getDefaultWriteParam();
                if (param != null) param.setProgressiveMode(mode);
                for (Metadata meta : new Metadata[]{new Metadata(0, null), new Metadata(0, "1"),
                        new Metadata(0, "2"), new Metadata(0, "7"), new Metadata(1, "1"),
                        new Metadata(2, "7"), new Metadata(3, null), new Metadata(0, ""),
                        new Metadata(0, "bad"), null}) {
                    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                    try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
                        writer.setOutput(out);
                        writer.write(null, new IIOImage(image, null, meta), param);
                        System.out.print(mode + " ");
                    } catch (Exception e) {
                        System.out.println(mode + " " + e.getClass().getName());
                        continue;
                    }
                    if (param != null && param.getProgressiveMode() != mode)
                        throw new AssertionError("mutated write param");
                    System.out.println((meta == null ? "-" : meta.requested) + " " + bytes.toByteArray()[28]);
                }
            }
            boolean incompatible = args.length != 0 && args[0].equals("incompatible");
            copy(writer, incompatible);
            if (incompatible && verified < 6) throw new AssertionError("missing color key tests");
        } finally { writer.dispose(); }
    }
}
