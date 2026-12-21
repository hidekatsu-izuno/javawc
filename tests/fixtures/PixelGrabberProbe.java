import java.awt.image.*;
import java.util.Arrays;

public class PixelGrabberProbe {
    static class Delayed implements ImageProducer {
        ImageConsumer consumer;
        int starts;
        public void startProduction(ImageConsumer ic) {
            starts++;
            addConsumer(ic);
        }
        public void addConsumer(ImageConsumer ic) { consumer = ic; }
        public void removeConsumer(ImageConsumer ic) { if (ic == consumer) consumer = null; }
        public boolean isConsumer(ImageConsumer ic) { return consumer == ic; }
        public void requestTopDownLeftRightResend(ImageConsumer ic) {}
    }

    static void show(PixelGrabber grab) {
        Object data = grab.getPixels();
        System.out.println(grab.getWidth() + "x" + grab.getHeight() + " "
                + grab.getStatus() + "/" + grab.status() + " "
                + (grab.getColorModel() == ColorModel.getRGBdefault()) + " "
                + (data instanceof byte[] ? Arrays.toString((byte[])data) : Arrays.toString((int[])data)));
    }

    public static void main(String[] args) throws Exception {
        int[] src = {0,1,2,3,4,5,6,7,8,9,10,11};
        MemoryImageSource memory = new MemoryImageSource(4,3,src,8,-4);
        int[] dest = new int[9];
        PixelGrabber grab = new PixelGrabber(memory,1,1,2,2,dest,6,-4);
        show(grab);
        System.out.println(grab.grabPixels() + " " + grab.grabPixels(1) + " " + (dest == grab.getPixels()));
        show(grab);
        memory.setAnimated(true);
        grab = new PixelGrabber(memory,2,1,-2,-3,null,0,0);
        show(grab);
        grab.startGrabbing();
        show(grab);
        System.out.println(memory.isConsumer(grab));

        byte[] r = {0,-1,12,27};
        byte[] g = {0,1,2,3};
        byte[] b = {-1,0,6,7};
        IndexColorModel colors = new IndexColorModel(2,4,r,g,b,2);
        byte[] codes = {0,1,2,3,2,0};
        MemoryImageSource indexed = new MemoryImageSource(3,2,colors,codes,0,3);
        grab = new PixelGrabber(indexed,-1,-1,5,4,null,0,0);
        System.out.println(grab.grabPixels(1000));
        show(grab);
        grab = new PixelGrabber(indexed,3,1,-1,-1,null,0,0);
        System.out.println(grab.grabPixels());
        show(grab);

        BufferedImage image = new BufferedImage(3,2,BufferedImage.TYPE_INT_ARGB);
        image.setRGB(1,0,0xff123456);
        image.setRGB(2,1,0x80334455);
        grab = new PixelGrabber(image,1,0,-1,-1,true);
        System.out.println(grab.grabPixels(1000));
        show(grab);
        grab = new PixelGrabber(image,0,0,3,2,new int[6],0,3);
        grab.startGrabbing();
        show(grab);

        for (int type = 1; type <= 13; type++) {
            BufferedImage sample = new BufferedImage(3,2,type);
            ImageProducer producer = sample.getSource();
            if (sample.getSource() != producer) throw new AssertionError();
            sample.setRGB(1,0,0xffffffff);
            sample.setRGB(0,1,0xff000000);
            for (boolean force : new boolean[]{false,true}) {
                PixelGrabber read = new PixelGrabber(sample,0,0,-1,-1,force);
                System.out.println("format " + type + " " + force + " " + read.grabPixels(1000));
                show(read);
                if (producer.isConsumer(read)) throw new AssertionError();
            }
        }

        // Direct callbacks allow a palette and transfer type change mid-frame.
        grab = new PixelGrabber(image,0,0,3,2,false);
        grab.setDimensions(3,2);
        grab.setColorModel(colors);
        grab.setProperties(null);
        grab.setHints(1);
        grab.setPixels(0,0,3,1,colors,codes,0,3);
        show(grab);
        grab.setPixels(0,1,3,1,ColorModel.getRGBdefault(),src,4,4);
        show(grab);
        grab = new PixelGrabber(image,0,0,3,2,false);
        grab.setDimensions(3,2);
        grab.setPixels(0,0,3,1,colors,src,0,3);
        grab.setPixels(0,1,3,1,new IndexColorModel(2,4,b,g,r),src,1,3);
        show(grab);

        Delayed delayed = new Delayed();
        grab = new PixelGrabber(delayed,0,0,2,2,new int[4],0,2);
        System.out.println(grab.grabPixels(-1) + " " + grab.grabPixels(5));
        show(grab);
        grab.abortGrabbing();
        show(grab);
        grab.startGrabbing();
        grab.startGrabbing();
        show(grab);
        delayed.consumer.imageComplete(ImageConsumer.IMAGEERROR);
        System.out.println(grab.grabPixels() + " " + delayed.starts + " " + delayed.isConsumer(grab));
        show(grab);

        Delayed async = new Delayed();
        PixelGrabber waiting = new PixelGrabber(async,0,0,2,2,new int[4],0,2);
        waiting.startGrabbing();
        Thread worker = new Thread(() -> {
            try {
                Thread.sleep(20);
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
            ImageConsumer sink = async.consumer;
            sink.setDimensions(2,2);
            sink.setPixels(0,0,2,2,ColorModel.getRGBdefault(),src,1,4);
            sink.imageComplete(ImageConsumer.STATICIMAGEDONE);
        });
        worker.start();
        if (!waiting.grabPixels(3000)) throw new AssertionError("missed completion");
        worker.join();
        show(waiting);
    }
}
