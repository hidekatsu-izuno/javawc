import java.awt.Graphics;
import java.awt.Image;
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
        check(pending.getScaledInstance(1,1,Image.SCALE_SMOOTH));
    }
}
