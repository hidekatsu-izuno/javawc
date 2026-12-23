import java.awt.Point;
import java.awt.image.BufferedImage;
import java.awt.image.Raster;
import java.io.ByteArrayInputStream;
import java.util.Base64;
import javax.imageio.*;
import javax.imageio.stream.ImageInputStream;

public class ImagePngWideProbe {
    // RGB and RGBA, sequential and Adam7. Each 9x7 image uses the samples
    // [0,128,129,255,256,1057,1058,32767,32768,65280,65406,65407,65535]
    // at (x + 2*y + 3*band) % 13 to exercise rounding near boundaries.
    static final String[] DATA = {
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHEAIAAAAFaSx0AAAASklEQVR4nJXPOwoAMQwD0Qn4ItmD5nNybZTKZdwIHkwjAMXHakyxo69rYWvYmrZkg33mPbXZNpXUbtfRKaT5TiFNd3hP851Cmu/8M/qUYvfeK0cAAAAASUVORK5CYII=",
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHEAIAAAFybhziAAAAdElEQVR4nH1PWw6AIAwriRfRg8o4ed3WmaAJ8AOl62MAwOMysMPQ0MkbQiTGcQZLH/KnIZ7+7SOugsV4acSUMOlXrkuz6RVG7BnkZ0XMIENHWLcfyPLq9gFzqequjCLSXLQiqrm8td6eVoHaTsm1yp5edHkAo7uUYjsXJdcAAAAASUVORK5CYII=",
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHEAYAAACKC7sjAAAAUklEQVR4nJ3QQQoAIQwEwRbyEX3oGl8+K4ynHHOTwoYwAIolyMGWPk7MRNsqPeVpWjlWZB332QytMa2x6IbW+0s+hXZYJ2mHZRK6YZ2Eblgn+QHqlcYJd717+QAAAABJRU5ErkJggg==",
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHEAYAAAH9DIu1AAAAeklEQVR4nI2QUQ7AIAxCMfEi20Gnnpw5hZr44/4svhZaAGC+iQoW1AQkFPLpshUSLV9VXK9myaKyYeD996NHs2eYiFEC10g/3CmPaYCqKDwDu0DNnsall7ughbwNdmFfYpHKEICsDTpCbG1nn+kv6KhxJSeMY/wFD8lfyZ7GCR36cQAAAAAASUVORK5CYII=",
        // Same layouts with only the low byte of each sample (8-bit PNG).
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAIAAABV+fA3AAAAOklEQVR4nG3NsQ0AIAwDwV8lDJrA5AYllK4sXeEHrY1OvAVlUAspoTZedRJ5rbny2iGvP+S1Q14ndAHxcEwk2aC/FAAAAABJRU5ErkJggg==",
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAIAAAEi/sChAAAAV0lEQVR4nF2OwQ3AIAwDvQoZFMLk7qVQCfpApwPHQXJopOQu6NlwzaaQ1eUEvJWNxAmIwzW5plFjl2x4VumGg6kPq6xqooQ8vrYTZ4V+/rLiub50+lnzALBKTCQcpvEsAAAAAElFTkSuQmCC",
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAYAAADam2dgAAAAP0lEQVR4nH3OwQkAIBADwW1FC1Wv8hhBfeY3sBAC6iw0qjFNmZjLLFMmxKhq46ykaMqEGO8VUvxXYrxXSPFd2ePpZToHqMecAAAAAElFTkSuQmCC",
        "iVBORw0KGgoAAAANSUhEUgAAAAkAAAAHCAYAAAGtnFf2AAAAYklEQVR4nG2OyRHAMAgDt5W4UB+VE0mZ+JH44QHWEgiqwZhAddLVugwL1aG66Jpn/vVCJDO0NHr/2iPHlKb+YDeS+wi7kcyX2M17xEOCCNhumBWOK7cTcIJe+0RrCcIJfrffd7RlOpFACcwAAAAASUVORK5CYII=",
    };

    static void read(byte[] bytes, int type, int mode) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))) {
            reader.setInput(in);
            BufferedImage parent = new BufferedImage(13, 11, type);
            for (int y = 0; y < 11; y++) for (int x = 0; x < 13; x++)
                parent.setRGB(x, y, 0xff386195);
            BufferedImage target = parent.getSubimage(2, 2, 9, 7);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setDestination(target);
            if (mode == 1) {
                p.setSourceSubsampling(2, 2, 1, 0);
                p.setDestinationOffset(new Point(1, 2));
            }
            if (mode == 2) p.setSourceProgressivePasses(2, 3);
            if (reader.read(0, p) != target) throw new AssertionError();
            Raster r = parent.getRaster();
            StringBuilder line = new StringBuilder();
            for (int y = 0; y < 11; y++) for (int x = 0; x < 13; x++)
                for (int b = 0; b < r.getNumBands(); b++)
                    line.append(' ').append(r.getSample(x, y, b));
            System.out.println(bytes[24] + "/" + bytes[25] + "/" + bytes[28] + "/" + type + "/" + mode + line);
        } finally { reader.dispose(); }
    }

    static void requestedType(byte[] bytes, int type) throws Exception {
        ImageReader reader = ImageIO.getImageReadersByFormatName("png").next();
        try (ImageInputStream in = ImageIO.createImageInputStream(new ByteArrayInputStream(bytes))) {
            reader.setInput(in);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setDestinationType(ImageTypeSpecifier.createFromBufferedImageType(type));
            System.out.print("type " + bytes[24] + "/" + bytes[25] + "/" + bytes[28] + "/" + type + " ");
            p.setSourceRegion(new java.awt.Rectangle(1, 1, 7, 5));
            p.setSourceSubsampling(2, 2, 1, 0);
            p.setDestinationOffset(new Point(1, 1));
            try {
                BufferedImage result = reader.read(0, p);
                System.out.print(result.getType());
                for (int y = 0; y < result.getHeight(); y++)
                    for (int x = 0; x < result.getWidth(); x++)
                        System.out.print(" " + result.getRGB(x, y));
                System.out.println();
            } catch (Exception e) {
                System.out.println(e.getClass().getName());
            }
        } finally { reader.dispose(); }
    }

    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (String data : DATA) {
            byte[] bytes = Base64.getDecoder().decode(data);
            for (int type = 1; type <= 13; type++) requestedType(bytes, type);
            int[] types = bytes[25] == 2 ? new int[]{1,4,5,8,9} : new int[]{2,3,6,7};
            for (int type : types)
                for (int mode = 0; mode < (bytes[28] == 1 ? 3 : 2); mode++)
                    read(bytes, type, mode);
        }
    }
}
