import java.awt.Point;
import java.awt.color.ICC_ColorSpace;
import java.awt.color.ICC_Profile;
import java.awt.color.ICC_ProfileRGB;
import java.awt.color.ProfileDataException;
import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import javax.imageio.plugins.bmp.BMPImageWriteParam;
import javax.imageio.stream.ImageOutputStream;
import java.io.File;
import java.nio.file.Files;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

// Build the file independently of ImageIO, including padding and unused high bits.
public class ImageBmpRasterProbe {
    static byte[] bmp(int depth, int mode, boolean top) {
        int w = 37, h = 17;
        int stride = (w * depth + 31) / 32 * 4;
        int colors = depth <= 8 ? 1 << depth : 0;
        boolean masks = depth >= 16 && mode != 0;
        int offset = 54 + 4 * colors + (masks ? 12 : 0);
        ByteBuffer b = ByteBuffer.allocate(offset + h * stride).order(ByteOrder.LITTLE_ENDIAN);
        b.putShort((short)0x4d42).putInt(b.capacity()).putInt(0).putInt(offset);
        b.putInt(40).putInt(w).putInt(top ? -h : h).putShort((short)1).putShort((short)depth);
        b.putInt(masks ? 3 : 0).putInt(h * stride).putInt(0).putInt(0).putInt(colors).putInt(0);
        if (masks) {
            if (depth == 16) b.putInt(0xf800).putInt(0x7e0).putInt(31);
            else b.putInt(255).putInt(0xff00).putInt(0xff0000);
        }
        BufferedImage palette = new BufferedImage(1, 1, BufferedImage.TYPE_BYTE_INDEXED);
        for (int i = 0; i < colors; i++) {
            int rgb = mode == 0 ? (255 * i / (colors - 1)) * 0x010101 : palette.getColorModel().getRGB(i);
            b.putInt(rgb & 0xffffff);
        }
        for (int y = 0; y < h; y++) {
            int start = offset + (top ? y : h - 1 - y) * stride;
            for (int x = 0; x < stride; x++) b.put(start + x, (byte)(x * 73 + y * 31 + 187));
        }
        return b.array();
    }

    // Alternate encoded runs with word-aligned literal sequences. The source
    // width is odd so both half-byte alignment and row transitions matter.
    static byte[] rle(int depth, int mode, int variant) {
        byte[] src = bmp(depth, mode, false);
        int offset = 54 + 4 * (1 << depth);
        ByteBuffer b = ByteBuffer.allocate(src.length + 256).order(ByteOrder.LITTLE_ENDIAN);
        b.put(src, 0, offset);
        b.putInt(30, depth == 4 ? 2 : 1);
        for (int y = 0; y < 17; y++) {
            int seed = y * 31 + 23;
            if (variant == 3) {
                b.put((byte)37).put((byte)seed).putShort((short)0);
                continue;
            }
            b.put((byte)5).put((byte)seed);
            if (variant == 2 && y == 4) {
                b.putInt(0x02030200); // advance by (3, 2) from x=5
                y += 2;
            } else if (variant == 1) {
                b.putInt(0x00030200); // advance by (3, 0)
            } else {
                b.put((byte)3).put((byte)(seed + 1));
            }
            for (int n : new int[]{9, 8}) {
                b.put((byte)0).put((byte)n);
                int len = depth == 4 ? (n + 1) / 2 : n;
                for (int i = 0; i < len; i++) b.put((byte)(seed + 73 * i));
                if ((len & 1) != 0) b.put((byte)0);
            }
            b.put((byte)12).put((byte)(seed + 17));
            if (y != 16 || variant == 0) b.putShort((short)0);
        }
        b.put((byte)0).put((byte)1);
        b.putInt(2, b.position()).putInt(34, b.position() - offset);
        return Arrays.copyOf(b.array(), b.position());
    }

    static byte[] extended(int size, int depth, int mode, boolean top) {
        byte[] src = bmp(depth, mode, top);
        int colors = depth <= 8 ? 1 << depth : 0;
        int start = 54 + 4 * colors + (depth >= 16 && mode != 0 ? 12 : 0);
        int offset = 14 + size + (size == 12 ? 3 : 4) * colors;
        ByteBuffer b = ByteBuffer.allocate(offset + src.length - start).order(ByteOrder.LITTLE_ENDIAN);
        b.put(src, 0, 14).putInt(size);
        b.putInt(2, b.capacity()).putInt(10, offset);
        if (size == 12) {
            b.putShort((short)37).putShort((short)17).putShort((short)1).putShort((short)depth);
            for (int i = 0; i < colors; i++) b.put(src, 54 + i * 4, 3);
        } else {
            b.put(src, 18, 36);
            if (depth >= 16 && mode != 0) b.put(src, 54, 12);
            if (depth == 32 && mode == 0 && size >= 56) b.putInt(66, 0xff000000);
            if (size >= 108) b.putInt(70, 0x73524742);
            b.position(14 + size);
            b.put(src, 54, 4 * colors);
        }
        b.put(src, start, src.length - start);
        return b.array();
    }

    static boolean checkProfile;
    static byte[] expectedRed;
    static void show(BufferedImage image) {
        int w = image.getWidth(), h = image.getHeight();
        int bands = image.getRaster().getNumBands();
        int hash = 1;
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++)
            for (int i = 0; i < bands; i++)
                hash = 31 * hash + image.getRaster().getSample(x, y, i);
        if (checkProfile) {
            if (image.getColorModel().getColorSpace().isCS_sRGB()) throw new AssertionError("missing ICC");
            ICC_Profile embedded = ((ICC_ColorSpace) image.getColorModel().getColorSpace()).getProfile();
            if (!Arrays.equals(expectedRed, embedded.getData(ICC_Profile.icSigRedColorantTag)))
                throw new AssertionError("wrong red colorant");
            int[] pixels = image.getRGB(0, 0, w, h, null, 0, w);
            StringBuilder line = new StringBuilder("profiled");
            line.append(' ').append(image.getType()).append(' ').append(w).append(' ').append(h)
                    .append(' ').append(bands).append(' ').append(hash);
            BufferedImage child = image.getSubimage(1, 1, w-1, h-1);
            for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
                int argb = pixels[y*w+x];
                if (image.getRGB(x,y) != argb || (x > 0 && y > 0 && child.getRGB(x-1,y-1) != argb)
                        || image.getColorModel().getRGB(image.getRaster().getDataElements(x,y,null)) != argb)
                    throw new AssertionError("inconsistent color at " + x + "," + y);
                for (int shift = 24; shift >= 0; shift -= 8) line.append(' ').append((argb >>> shift) & 255);
            }
            System.out.println(line);
            if (!(embedded instanceof ICC_ProfileRGB)) {
                System.out.println("lut " + Arrays.hashCode(embedded.getData(ICC_Profile.icSigAToB0Tag)));
                if (image.getType() == BufferedImage.TYPE_3BYTE_BGR) {
                    for (int color : new int[]{0xff124ca7, 0xffdaa530, 0xff82bbd3}) {
                        image.setRGB(0, 0, color);
                        StringBuilder converted = new StringBuilder("encoded");
                        for (int band = 0; band < 3; band++)
                            converted.append(' ').append(image.getRaster().getSample(0, 0, band));
                        System.out.println(converted);
                    }
                }
                return;
            }
            ICC_ProfileRGB rgb = (ICC_ProfileRGB) embedded;
            for (int channel = 0; channel < 3; channel++) {
                try { System.out.println("gamma " + rgb.getGamma(channel)); }
                catch (ProfileDataException e) { System.out.println("no gamma"); }
                try { System.out.println("samples " + rgb.getTRC(channel).length); }
                catch (ProfileDataException e) { System.out.println("not a table"); }
                catch (ArrayIndexOutOfBoundsException e) { System.out.println("invalid table size"); }
            }
            return;
        }
        System.out.println(image.getType() + " " + w + "x" + h + " " + bands + " " + hash
            + " " + Arrays.hashCode(image.getRGB(0, 0, w, h, null, 0, w)));
    }

    static void read(byte[] bytes, boolean existing) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("bmp").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceRegion(new Rectangle(1, 2, 33, 14));
            p.setSourceSubsampling(3, 2, 1, 1);
            p.setDestinationOffset(new Point(2, 1));
            if (existing) {
                // Nonzero samples distinguish packed bit merging from replacement.
                BufferedImage dest = ImageIO.read(new ByteArrayInputStream(bytes));
                p.setDestination(dest);
            }
            show(reader.read(0, p));
        } finally { reader.dispose(); }
    }

    static byte[] write(BufferedImage image, boolean top) throws Exception {
        BufferedImage view = image.getSubimage(3, 2, 29, 13);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        if (!top) {
            if (!ImageIO.write(view, "BMP", bytes)) throw new AssertionError();
        } else {
            ImageWriter writer = ImageIO.getImageWritersByFormatName("bmp").next();
            try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
                writer.setOutput(out);
                BMPImageWriteParam p = (BMPImageWriteParam) writer.getDefaultWriteParam();
                p.setTopDown(true);
                p.setSourceSubsampling(2, 3, 1, 2);
                writer.write(null, new IIOImage(view, null, null), p);
            } finally { writer.dispose(); }
        }
        return bytes.toByteArray();
    }

    static void output(byte[] data) throws Exception {
        ByteBuffer header = ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN);
        System.out.println("output " + header.getShort(28) + " " + header.getInt(30) + " "
                + header.getInt(22) + " " + header.getInt(10) + " "
                + Arrays.hashCode(Arrays.copyOfRange(data, 54, header.getInt(10))));
        show(ImageIO.read(new ByteArrayInputStream(data)));
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        if (args.length != 0 && args[0].equals("profiles")) {
            profiles(args.length > 1);
            return;
        }
        if (args.length != 0 && args[0].equals("bands")) {
            bands();
            return;
        }
        if (args.length != 0 && args[0].equals("embedded")) {
            embedded(args.length == 2);
            return;
        }
        if (args.length != 0 && args[0].startsWith("rle")) {
            compressed(args[0]);
            return;
        }
        if (args.length != 0 && args[0].equals("extensions")) {
            headers(new int[]{52, 56});
            return;
        }
        headers(new int[]{12, 108, 124});
        uncompressed(args);
    }

    // Generate on OpenJDK and pass the same compressed payload to both readers.
    static void embedded(boolean generate) throws Exception {
        for (String format : new String[]{"png", "jpeg"}) {
            boolean jpeg = format.equals("jpeg");
            for (int type : new int[]{5, 6, 10, 13}) {
                if (jpeg && (type == 6 || type == 13)) continue;
                File file = new File(format + type + ".bmp");
                if (generate) {
                    BufferedImage image = new BufferedImage(37, 17, type);
                    for (int y = 0; y < 17; y++) for (int x = 0; x < 37; x++) {
                        int gray = jpeg ? (x / 8 + y / 8) * 32 : (x * 31 + y * 13) & 255;
                        if (type == 10 || type == 13) image.getRaster().setSample(x, y, 0, gray);
                        else image.setRGB(x, y, (gray << 24) | gray * 0x010101);
                    }
                    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                    if (!ImageIO.write(image, format, bytes)) throw new AssertionError(format);
                    ByteBuffer b = ByteBuffer.allocate(54 + bytes.size()).order(ByteOrder.LITTLE_ENDIAN);
                    b.putShort((short)0x4d42).putInt(b.capacity()).putInt(0).putInt(54);
                    b.putInt(40).putInt(37).putInt(17).putShort((short)1).putShort((short)0);
                    b.putInt(jpeg ? 4 : 5).putInt(bytes.size());
                    b.position(54);
                    b.put(bytes.toByteArray());
                    Files.write(file.toPath(), b.array());
                }
                byte[] data = Files.readAllBytes(file.toPath());
                System.out.println(file.getName());
                show(ImageIO.read(new ByteArrayInputStream(data)));
                read(data, false);
                read(data, true);
            }
        }
    }

    static void bands() throws Exception {
        int[][][] maps = {
            {null, null}, {{0}, null}, {null, {0}}, {{0}, {0}}, {{1}, {0}},
            {{0}, {1}}, {{0,1}, {0,1}}, {{0,1,2}, {0,1,2}},
            {{2,1,0}, {0,1,2}}, {{1,2,0}, {0,1,2}}, {{0,1,2}, {2,1,0}},
            {{3}, {0}}, {{0}, {3}}, {{}, {}}, {{0,1,2,3}, {0,1,2,3}},
            {{3,2,1,0}, {0,1,2,3}}, {{4}, {0}}
        };
        for (int depth : new int[]{1, 4, 8, 16, 32}) {
            int variants = depth == 1 ? 1 : depth == 8 ? 4 : depth == 32 ? 3 : 2;
            for (int mode = 0; mode < variants; mode++) {
                byte[] bytes;
                if (depth == 32 && mode == 2) bytes = extended(108, 32, 0, true);
                else if (depth == 4 && mode == 1) bytes = rle(depth, 0, 3);
                else if (depth == 8 && mode >= 2) bytes = rle(depth, mode - 2, 3);
                else bytes = bmp(depth, mode, false);
                for (int dest = 0; dest < 3; dest++) {
                    for (int i = 0; i < maps.length; i++) {
                        System.out.print(depth + "/" + mode + "/" + dest + "/" + i + " ");
                        ImageReader reader = ImageIO.getImageReadersByFormatName("bmp").next();
                        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))) {
                            reader.setInput(in);
                            ImageReadParam p = reader.getDefaultReadParam();
                            p.setSourceBands(maps[i][0]);
                            p.setDestinationBands(maps[i][1]);
                            if (dest != 0) p.setDestination(ImageIO.read(new ByteArrayInputStream(bytes)));
                            if (dest == 2) {
                                p.setSourceRegion(new Rectangle(2, 3, 25, 12));
                                p.setSourceSubsampling(3, 2, 0, 1);
                            }
                            show(reader.read(0, p));
                        } catch (RuntimeException | java.io.IOException e) {
                            System.out.println(e.getClass().getName());
                        } finally { reader.dispose(); }
                    }
                }
            }
        }
    }

    static void compressed(String test) throws Exception {
        boolean diagnostic = test.equals("rle-diagnostic");
        for (int depth : new int[]{4, 8}) {
            for (int mode = 0; mode <= (depth == 8 ? 1 : 0); mode++) {
                for (int variant = 0; variant <= 3; variant++) {
                    if (test.equals("rle-basic") && variant != 3 && !(depth == 8 && variant == 0)) continue;
                    byte[] bytes = rle(depth, mode, variant);
                    System.out.println("RLE " + depth + "/" + mode + "/" + variant);
                    try {
                        show(ImageIO.read(new ByteArrayInputStream(bytes)));
                        read(bytes, false);
                        read(bytes, true);
                    } catch (ArrayIndexOutOfBoundsException e) {
                        if (!diagnostic) throw e;
                        System.out.println(e.getClass().getName() + " " + e.getMessage());
                    }
                }
            }
        }
    }

    static void headers(int[] sizes) throws Exception {
        for (int size : sizes) {
            for (int depth : new int[]{1, 4, 8, 16, 24, 32}) {
                if (size == 12 && (depth == 16 || depth == 32)) continue;
                for (int mode = 0; mode <= (depth >= 8 && depth != 24 ? 1 : 0); mode++) {
                    System.out.println("header " + size + "/" + depth + "/" + mode);
                    byte[] data = extended(size, depth, mode, size != 12);
                    try {
                        show(ImageIO.read(new ByteArrayInputStream(data)));
                        read(data, false);
                        read(data, true);
                    } catch (IIOException e) { System.out.println("unsupported"); }
                }
            }
        }
    }

    static void profiles(boolean numericIcc) throws Exception {
        byte[] linear = Files.readAllBytes(new File("linear.icc").toPath());
        for (int tag : new int[]{0x4c494e4b, 0x4d424544, 3, 4}) {
            profileCases(tag, linear, numericIcc);
        }
        if (numericIcc) for (String name : new String[]{"swapped.icc", "param0.icc", "param1.icc", "lut8.icc", "lut16.icc", "mixed.icc", "paired.icc", "float-xyz.icc", "float-lab.icc"})
            profileCases(4, Files.readAllBytes(new File(name).toPath()), true);
    }

    static void profileCases(int tag, byte[] linear, boolean numericIcc) throws Exception {
        byte[] profile = tag == 0x4c494e4b || tag == 3 ? "missing.icc\0".getBytes("US-ASCII") : linear;
        for (int depth : new int[]{1, 4, 8, 16, 24, 32}) {
            // Numeric 4 uses actual ICC conversion for direct color.
            checkProfile = tag == 4 && depth > 8;
            if (checkProfile && !numericIcc) continue;
            if (checkProfile) expectedRed = ByteBuffer.wrap(profile).getInt(12) == 0x73636e72
                    ? null : ICC_Profile.getInstance(profile).getData(ICC_Profile.icSigRedColorantTag);
            byte[] src = extended(124, depth, 0, true);
            ByteBuffer b = ByteBuffer.allocate(src.length + profile.length).order(ByteOrder.LITTLE_ENDIAN);
            b.put(src).put(profile);
            b.putInt(2, b.capacity()).putInt(70, tag);
            b.putInt(126, src.length - 14).putInt(130, profile.length);
            System.out.println("profile " + tag + "/" + depth);
            for (int mode = 0; mode < 3; mode++) {
                try {
                    if (mode == 0) show(ImageIO.read(new ByteArrayInputStream(b.array())));
                    else read(b.array(), mode == 2);
                } catch (Exception e) { System.out.println(e.getClass().getName()); }
            }
        }
    }

    static void uncompressed(String[] args) throws Exception {
        for (int depth : new int[]{1, 4, 8, 16, 24, 32}) for (int mode = 0; mode <= (depth >= 8 && depth != 24 ? 1 : 0); mode++)
            for (boolean top : new boolean[]{false, true}) {
                System.out.println(depth + "/" + mode + "/" + top);
                byte[] bytes = bmp(depth, mode, top);
                BufferedImage image = ImageIO.read(new ByteArrayInputStream(bytes));
                show(image);
                read(bytes, false);
                read(bytes, true);
                File file = new File("raster-" + depth + "-" + mode + "-" + top + ".bmp");
                if (args.length == 0) Files.write(file.toPath(), write(image, top));
                output(Files.readAllBytes(file.toPath()));
            }
    }
}
