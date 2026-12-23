import java.awt.Graphics;
import java.awt.Image;
import java.awt.Toolkit;
import java.awt.image.MemoryImageSource;
import java.awt.image.BufferedImage;
import java.awt.image.PixelGrabber;
import java.util.Arrays;

public class ScaledImageProbe {
    static void check(Image image) throws Exception {
        PixelGrabber reader = new PixelGrabber(image,0,0,-1,-1,true);
        if (!reader.grabPixels(3000)) throw new AssertionError();
        int w = reader.getWidth(), h = reader.getHeight();
        System.out.println(w + "x" + h + " " + Arrays.toString((int[])reader.getPixels()));
        BufferedImage target = new BufferedImage(w,h,BufferedImage.TYPE_INT_ARGB);
        Graphics g = target.getGraphics();
        try {
            int retries = 0;
            while (!g.drawImage(image,0,0,null)) {
                if (++retries > 500) throw new AssertionError("drawing timed out");
                Thread.sleep(2);
            }
        } finally {
            g.dispose();
        }
        System.out.println(image.getWidth(null) + "x" + image.getHeight(null) + " "
                + Arrays.toString(target.getRGB(0,0,w,h,null,0,w)));
    }
    static void frame(Image image) {
        BufferedImage out = new BufferedImage(4, 2, BufferedImage.TYPE_INT_ARGB);
        Graphics g = out.getGraphics();
        boolean ready = g.drawImage(image, 0, 0, null);
        g.dispose();
        Toolkit toolkit = Toolkit.getDefaultToolkit();
        System.out.println("frame " + ready + " " + toolkit.checkImage(image, -1, -1, null)
                + " " + toolkit.prepareImage(image, -1, -1, null)
                + " " + Arrays.toString(out.getRGB(0, 0, 4, 2, null, 0, 4)));
    }

    static void animation(int mode) {
        int[] pixels = {0xff112233, 0xff445566};
        MemoryImageSource source = new MemoryImageSource(2, 1, pixels, 0, 2);
        source.setAnimated(true);
        Toolkit toolkit = Toolkit.getDefaultToolkit();
        Image image = toolkit.createImage(source).getScaledInstance(4, 2, mode);
        frame(image);
        pixels[0] = 0xffabcdef;
        pixels[1] = 0xff123456;
        source.newPixels(1, 0, 1, 1);
        frame(image);
        source.newPixels(0, 0, 1, 1, false);
        frame(image);
        source.newPixels();
        frame(image);
        image.flush();
        pixels[0] = 0xff111111;
        frame(image);
        source.setAnimated(false);
        frame(image);
    }

    static class Watch implements java.awt.image.ImageObserver {
        final Image expected;
        final String name;
        Watch(Image image, String name) { expected = image; this.name = name; }
        public boolean imageUpdate(Image image, int flags, int x, int y, int w, int h) {
            if (image != expected) throw new AssertionError();
            int status = Toolkit.getDefaultToolkit().checkImage(image, -1, -1, null);
            System.out.println(name + " " + flags + " " + x + "," + y + " " + w + "x" + h
                    + " loaded " + status + " " + image.getWidth(null) + "x" + image.getHeight(null));
            return !name.equals("once");
        }
    }

    static void initialDraw(boolean animated) {
        MemoryImageSource source = new MemoryImageSource(2, 1, new int[]{0xff112233, 0xff445566}, 0, 2);
        source.setAnimated(animated);
        Toolkit tk = Toolkit.getDefaultToolkit();
        Image image = tk.createImage(source).getScaledInstance(4, 2, Image.SCALE_FAST);
        tk.prepareImage(image, -1, -1, new Watch(image, "initial") {
            public boolean imageUpdate(Image img, int flags, int x, int y, int w, int h) {
                super.imageUpdate(img, flags, x, y, w, h);
                if ((flags & (SOMEBITS | FRAMEBITS | ALLBITS)) != 0) {
                    BufferedImage out = new BufferedImage(4, 2, BufferedImage.TYPE_INT_ARGB);
                    Graphics g = out.getGraphics();
                    boolean loaded = g.drawImage(img, 0, 0, null);
                    g.dispose();
                    System.out.println("inside " + loaded + " " + Integer.toHexString(out.getRGB(0, 0))
                            + " " + Integer.toHexString(out.getRGB(3, 1)));
                }
                return true;
            }
        });
        source.setAnimated(false);
    }

    static void observe(boolean scaled) {
        int[] pixels = {0xff112233, 0xff445566};
        MemoryImageSource source = new MemoryImageSource(2, 1, pixels, 0, 2);
        source.setAnimated(true);
        Toolkit toolkit = Toolkit.getDefaultToolkit();
        Image image = toolkit.createImage(source);
        if (scaled) image = image.getScaledInstance(4, 2, Image.SCALE_FAST);
        Graphics g = new BufferedImage(4, 2, BufferedImage.TYPE_INT_ARGB).getGraphics();
        Watch watch = new Watch(image, "draw");
        g.drawImage(image, 0, 0, watch);
        g.drawImage(image, 0, 0, watch);
        System.out.println("register");
        toolkit.prepareImage(image, -1, -1, new Watch(image, "prepare"));
        toolkit.checkImage(image, -1, -1, new Watch(image, "check"));
        g.drawImage(image, 0, 0, new Watch(image, "once"));
        source.newPixels(1, 0, 1, 1);
        System.out.println("partial");
        source.newPixels(0, 0, 1, 1, false);
        source.newPixels();
        System.out.println("flush");
        image.flush();
        source.newPixels();
        toolkit.prepareImage(image, -1, -1, new Watch(image, "again"));
        source.setAnimated(false);
        g.dispose();
    }

    static String value(Object property) {
        if (property == Image.UndefinedProperty) return "undefined";
        return String.valueOf(property);
    }

    static void properties(boolean scaled, boolean animated) {
        java.util.Hashtable<String, Object> map = new java.util.Hashtable<>();
        Object token = new Object();
        map.put("key", "initial");
        map.put("token", token);
        MemoryImageSource source = new MemoryImageSource(2, 1, new int[2], 0, 2, map);
        source.setAnimated(animated);
        Image image = Toolkit.getDefaultToolkit().createImage(source);
        if (scaled) image = image.getScaledInstance(4, 2, Image.SCALE_FAST);
        try { image.getGraphics(); System.out.println("graphics"); }
        catch (UnsupportedOperationException e) { System.out.println("graphics " + e.getMessage()); }
        try { image.getProperty(null, null); System.out.println("null key"); }
        catch (NullPointerException e) { System.out.println("null " + e.getMessage()); }
        if (!animated) System.out.println("before " + value(image.getProperty("key", null)));
        Watch watch = new Watch(image, "property") {
            public boolean imageUpdate(Image image, int flags, int x, int y, int w, int h) {
                if (flags == PROPERTIES)
                    System.out.println("callback " + value(image.getProperty("key", null)));
                return super.imageUpdate(image, flags, x, y, w, h);
            }
        };
        System.out.println("query " + value(image.getProperty("key", watch)));
        System.out.println("after " + value(image.getProperty("key", null)) + " "
                + value(image.getProperty("missing", watch)) + " "
                + value(image.getProperty("rescale", null)) + " "
                + (image.getProperty("token", null) == token));
        map.put("key", "changed");
        System.out.println("change " + value(image.getProperty("key", null)));
        source.newPixels();
        image.flush();
        System.out.println("flushed " + value(image.getProperty("key", null)));
        Toolkit.getDefaultToolkit().prepareImage(image, -1, -1, null);
        System.out.println("reload " + value(image.getProperty("key", null)));
        source.setAnimated(false);
    }

    public static void main(String[] args) throws Exception {
        BufferedImage image = new BufferedImage(4,3,BufferedImage.TYPE_INT_RGB);
        int[] pixels = {0x112233,0xff7766,0x226611,0xabaabb,0xdd1122,0x6622ab,
                0xcdefab,0x625264,0x7788ff,0x8844aa,0xbeef78,0xaa5522};
        Image pending = image.getScaledInstance(3,2,Image.SCALE_DEFAULT);
        image.setRGB(0,0,4,3,pixels,0,4);
        check(pending);
        check(image.getScaledInstance(2,-1,Image.SCALE_FAST));
        check(image.getScaledInstance(3,2,Image.SCALE_SMOOTH));
        check(image.getScaledInstance(-1,4,Image.SCALE_REPLICATE));
        check(image.getScaledInstance(6,4,Image.SCALE_AREA_AVERAGING));
        for (boolean scaled : new boolean[]{false, true}) {
            properties(scaled, false);
            properties(scaled, true);
        }
        initialDraw(false);
        initialDraw(true);
        observe(false);
        observe(true);
        animation(Image.SCALE_FAST);
        animation(Image.SCALE_SMOOTH);
        check(pending.getScaledInstance(1,1,Image.SCALE_SMOOTH));
    }
}
