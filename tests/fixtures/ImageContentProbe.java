import java.awt.Image;
import java.awt.image.*;
import java.io.*;
import java.net.*;
import java.util.Hashtable;
import java.util.concurrent.*;

public class ImageContentProbe implements ImageConsumer {
    static class Source extends URLConnection {
        final String mime;
        int calls;
        Source(URL url, String mime) { super(url); this.mime = mime; }
        public String getContentType() { return mime; }
        public void connect() {}
        public InputStream getInputStream() {
            calls++;
            return new ByteArrayInputStream(new byte[]{1, 2, 3});
        }
    }

    private final CountDownLatch done = new CountDownLatch(1);
    private final ImageProducer source;
    private int width, height, status;
    private final int[] colors = new int[2];

    ImageContentProbe(ImageProducer source) { this.source = source; }

    public void setDimensions(int w, int h) { width = w; height = h; }
    public void setHints(int hints) {}
    public void setProperties(Hashtable<?, ?> properties) {}
    public void setColorModel(ColorModel model) {}
    public void setPixels(int x, int y, int w, int h, ColorModel model, int[] data, int off, int scan) {
        for (int i = 0; i < w; i++) colors[x+i] = model.getRGB(data[off+i]);
    }
    public void setPixels(int x, int y, int w, int h, ColorModel model, byte[] data, int off, int scan) {
        for (int i = 0; i < w; i++) colors[x+i] = model.getRGB(data[off+i] & 255);
    }
    public void imageComplete(int result) {
        source.removeConsumer(this);
        status = result;
        done.countDown();
    }
    void read() throws Exception {
        source.addConsumer(this);
        source.addConsumer(this);
        System.out.println(source.isConsumer(this));
        source.removeConsumer(this);
        System.out.println(source.isConsumer(this));
        source.startProduction(this);
        if (!done.await(5, TimeUnit.SECONDS)) throw new AssertionError("no pixels");
        System.out.println(width + "x" + height + " " + status + " " + colors[0] + " " + colors[1]);
    }
    static void show(Object o) {
        System.out.println(o == null ? "-" : o.getClass().getName());
    }
    public static void main(String[] args) throws Exception {
        URL url = ImageContentProbe.class.getResource("/data/pixels.png");
        for (String type : new String[]{"image/png; x=yes", "image/jpeg", "image/gif",
                "image/x-xbitmap", "image/x-xpixmap", "image/jpg", "image/bmp", "IMAGE/PNG"}) {
            Source c = new Source(url, type);
            show(c.getContent());
            show(c.getContent(new Class[]{Object.class}));
            show(c.getContent(new Class[]{Image.class, ImageProducer.class}));
            show(c.getContent(new Class[]{ImageProducer.class, Image.class}));
            show(c.getContent(new Class[]{BufferedImage.class, InputStream.class}));
            show(c.getContent(new Class[0]));
            System.out.println(c.calls);
        }
        Source broken = new Source(url, "image/png");
        new ImageContentProbe((ImageProducer)broken.getContent()).read();
        new ImageContentProbe((ImageProducer)url.getContent()).read();
        Image image = (Image)url.getContent(new Class[]{Image.class});
        if (image.getAccelerationPriority() != 0.5f) throw new AssertionError();
        show(image);
        show(image.getSource());
        new ImageContentProbe(image.getSource()).read();
        draw(image);
        image.flush();
        draw(image);
    }

    static void draw(Image image) throws Exception {
        BufferedImage out = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
        java.awt.Graphics graphics = out.createGraphics();
        try {
            for (int i = 0; i < 500; i++) {
                if (graphics.drawImage(image, 0, 0, null)) break;
                Thread.sleep(10);
            }
        } finally {
            graphics.dispose();
        }
        System.out.println(image.getWidth(null) + "x" + image.getHeight(null)
                + " " + out.getRGB(0, 0) + " " + out.getRGB(1, 0));
    }
}
