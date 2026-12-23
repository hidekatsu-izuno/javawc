import java.awt.*;
import java.awt.image.*;
import java.io.ByteArrayOutputStream;
import java.net.URL;
import java.util.Arrays;
import javax.imageio.ImageIO;

public class AwtToolkitProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static void sample(Toolkit tk, Image image) throws Exception {
        tk.prepareImage(image, -1, -1, null);
        int[] argb = new int[2];
        PixelGrabber grabber = new PixelGrabber(image, 0, 0, 2, 1, argb, 0, 2);
        check(grabber.grabPixels());
        System.out.println(Arrays.toString(argb));
    }

    static class Watch implements ImageObserver {
        final Image expected;
        volatile boolean done;
        String events = "";
        Watch(Image image) { expected = image; }
        public boolean imageUpdate(Image image, int flags, int x, int y, int w, int h) {
            check(image == expected);
            events += flags + "/" + Toolkit.getDefaultToolkit().checkImage(image, -1, -1, null) + "@" + x + "," + y + ":" + w + "x" + h + " ";
            done = (flags & (ALLBITS | ERROR | ABORT)) != 0;
            return !done;
        }
    }

    static void observe(Toolkit tk, Image image, int method) throws Exception {
        Watch watch = new Watch(image);
        if (method == 0) tk.prepareImage(image, -1, -1, watch);
        if (method == 1) image.getWidth(watch);
        if (method == 2) {
            Graphics g = new BufferedImage(4, 4, BufferedImage.TYPE_INT_ARGB).getGraphics();
            g.drawImage(image, 0, 0, watch);
            g.dispose();
        }
        if (method == 3) {
            tk.checkImage(image, -1, -1, watch);
            tk.prepareImage(image, -1, -1, null);
        }
        // The JDK image fetcher can finish before drawImage installs its observer.
        for (int i = 0; !watch.done && i < 1000; i++) {
            if (method == 2 && (tk.checkImage(image, -1, -1, null) & 96) != 0) break;
            Thread.sleep(2);
        }
        int status = tk.checkImage(image, -1, -1, null);
        // The fetcher publishes PROPERTIES just after the ALLBITS callback.
        for (int i = 0; status == 35 && i < 1000; i++) {
            Thread.sleep(2);
            status = tk.checkImage(image, -1, -1, null);
        }
        System.out.println(method + " " + (method == 2 ? "" : watch.events) + "status " + status);
        if (method == 0 && (status & ImageObserver.ERROR) != 0) {
            Watch later = new Watch(image);
            System.out.println("retry " + tk.prepareImage(image, -1, -1, later) + " " + later.events
                    + tk.checkImage(image, -1, -1, null));
        }
    }

    static void snapshot(Toolkit tk, Image image) throws Exception {
        Watch watch = new Watch(image);
        if (!tk.prepareImage(image, -1, -1, watch)) {
            for (int i = 0; !watch.done && i < 1000; i++) Thread.sleep(2);
        }
        int status = tk.checkImage(image, -1, -1, null);
        for (int i = 0; status == 35 && i < 1000; i++) {
            Thread.sleep(2);
            status = tk.checkImage(image, -1, -1, null);
        }
        System.out.print("loaded " + status);
        if ((status & ImageObserver.ALLBITS) != 0) {
            check(image.getProperty("missing", null) == Image.UndefinedProperty);
            BufferedImage canvas = new BufferedImage(4, 4, BufferedImage.TYPE_INT_ARGB);
            Graphics g = canvas.getGraphics();
            g.drawImage(image, 0, 0, null);
            g.dispose();
            System.out.print(" " + image.getWidth(null) + "x" + image.getHeight(null)
                    + " " + Integer.toHexString(canvas.getRGB(0, 0)));
        }
        System.out.println();
    }

    static void reload(Toolkit tk, Image image) throws Exception {
        image.flush();
        System.out.println("flush " + tk.checkImage(image, -1, -1, null)
                + " " + image.getWidth(null) + "x" + image.getHeight(null));
        snapshot(tk, image);
    }

    static void replace(java.io.File file, byte[] data) throws Exception {
        try (java.io.FileOutputStream stream = new java.io.FileOutputStream(file)) {
            stream.write(data);
        }
    }

    static void reloads(Toolkit tk, java.io.File file, byte[] first, byte[] second) throws Exception {
        replace(file, first);
        Image cached = tk.getImage(file.toURI().toURL());
        snapshot(tk, cached);
        replace(file, second);
        snapshot(tk, cached);
        reload(tk, cached);
        replace(file, new byte[]{1, 2, 3});
        reload(tk, cached);
        replace(file, first);
        reload(tk, cached);
        byte[] bytes = new byte[Math.max(first.length, second.length) + 6];
        System.arraycopy(first, 0, bytes, 3, first.length);
        Image slice = tk.createImage(bytes, 3, bytes.length - 6);
        snapshot(tk, slice);
        System.arraycopy(second, 0, bytes, 3, second.length);
        snapshot(tk, slice);
        reload(tk, slice);
        bytes[3] = 0;
        reload(tk, slice);
        bytes[3] = second[0];
        reload(tk, slice);
    }

    public static void main(String[] args) throws Exception {
        Toolkit tk = Toolkit.getDefaultToolkit();
        check(tk == Toolkit.getDefaultToolkit());
        for (String key : new String[]{"DnD.Autoscroll.initialDelay", "DnD.Autoscroll.interval",
                "DnD.Autoscroll.cursorHysteresis", "awt.dynamicLayoutSupported",
                "awt.mouse.numButtons", "awt.font.desktophints", "unknown"})
            System.out.println(key + " " + tk.getDesktopProperty(key));
        try {
            tk.getDesktopProperty(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        java.beans.PropertyChangeListener listener = e -> { throw new AssertionError(); };
        tk.addPropertyChangeListener("sample", listener);
        check(tk.getPropertyChangeListeners("sample")[0] == listener);
        check(tk.getPropertyChangeListeners()[0] instanceof java.beans.PropertyChangeListenerProxy);
        tk.removePropertyChangeListener("sample", listener);
        check(tk.getPropertyChangeListeners("sample").length == 0);
        try {
            tk.setDynamicLayout(true);
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        try {
            tk.isDynamicLayoutActive();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        System.out.println(Toolkit.getProperty("AWT.enter", "missing"));
        System.out.println(Toolkit.getProperty("missing-key", "fallback"));
        tk.getFontList()[0] = "changed";
        System.out.println(Arrays.toString(tk.getFontList()));
        Font font = new Font("Dialog", Font.PLAIN, 12);
        check(tk.getFontMetrics(font).getFont().equals(font));
        try {
            tk.getColorModel();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        BufferedImage img = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
        img.setRGB(0, 0, 0xffff0000);
        img.setRGB(1, 0, 0xff0000ff);
        System.out.println(tk.checkImage(img, -1, -1, null));
        check(tk.prepareImage(img, -1, -1, null));
        sample(tk, tk.createImage(img.getSource()));
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        check(ImageIO.write(img, "png", output));
        byte[] png = output.toByteArray();
        sample(tk, tk.createImage(png));
        byte[] padded = new byte[png.length + 2];
        System.arraycopy(png, 0, padded, 1, png.length);
        sample(tk, tk.createImage(padded, 1, png.length));
        String path = "nonexistent-toolkit-image.png";
        URL url = new URL("file:/nonexistent-toolkit-image.png");
        check(tk.getImage(path) == tk.getImage(path));
        check(tk.getImage(url) == tk.getImage(url));
        check(tk.createImage(path) != tk.getImage(path));
        check(tk.createImage(url) != tk.getImage(url));
        output.reset();
        check(ImageIO.write(new BufferedImage(3, 2, BufferedImage.TYPE_INT_RGB), "png", output));
        byte[] data = output.toByteArray();
        java.io.File file = new java.io.File("toolkit-observed.png");
        try (java.io.FileOutputStream stream = new java.io.FileOutputStream(file)) {
            stream.write(data);
        }
        for (int method = 0; method <= 3; method++) {
            observe(tk, tk.createImage(data), method);
            observe(tk, tk.createImage(file.toURI().toURL()), method);
            observe(tk, tk.createImage(new byte[]{1, 2, 3}), method);
        }
        reloads(tk, file, png, data);
        System.out.println("ok");
    }
}
