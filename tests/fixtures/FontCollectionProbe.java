import java.awt.*;
import java.io.*;
import java.util.Arrays;
import java.util.Locale;

public class FontCollectionProbe {
    static class Stream extends FileInputStream {
        boolean closed;
        Stream(File file) throws IOException { super(file); }
        public void close() throws IOException { closed = true; super.close(); }
    }

    public static void main(String[] args) throws Exception {
        for (String path : new String[]{"sans.ttf", "pair.ttc"}) {
            File file = new File(path);
            Font single = Font.createFont(Font.TRUETYPE_FONT, file);
            System.out.println(single.getFontName());
            try (Stream stream = new Stream(file)) {
                Font[] faces = Font.createFonts(stream);
                System.out.println(stream.closed);
                System.out.println(Arrays.equals(faces, Font.createFonts(file)));
                for (Font face : faces)
                    System.out.println(face.getFontName() + " " + face.getSize() + " " + face.getStyle());
            }
        }
        try {
            Font.createFonts(new ByteArrayInputStream(new byte[]{1,2,3}));
            throw new AssertionError();
        } catch (FontFormatException expected) {}
        GraphicsEnvironment env = GraphicsEnvironment.getLocalGraphicsEnvironment();
        System.out.println(env.registerFont(new Font("Dialog", Font.PLAIN, 12)));
        System.out.println(env.registerFont(Font.createFont(0, new File("sans.ttf"))));
        for (Font f : env.getAllFonts()) if (f.getSize() != 1) throw new AssertionError();
        for (String name : new String[]{"Dialog", "Serif", "DejaVu Sans"})
            System.out.println(Arrays.asList(env.getAvailableFontFamilyNames(Locale.US)).contains(name));
        System.out.println(env.getAvailableFontFamilyNames().length > 0);
        Graphics2D g = env.createGraphics(new java.awt.image.BufferedImage(2, 2, 2));
        GraphicsDevice device = g.getDeviceConfiguration().getDevice();
        GraphicsConfiguration selected = device.getBestConfiguration(new GraphicsConfigTemplate() {
            public GraphicsConfiguration getBestConfiguration(GraphicsConfiguration[] options) {
                return options[0];
            }
            public boolean isGraphicsConfigSupported(GraphicsConfiguration c) { return true; }
        });
        System.out.println(selected == device.getDefaultConfiguration());
        System.out.println(device.getAvailableAcceleratedMemory());
        g.dispose();
    }
}
