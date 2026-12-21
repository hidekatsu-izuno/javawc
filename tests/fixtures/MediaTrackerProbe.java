import java.awt.*;
import java.awt.image.*;

public class MediaTrackerProbe {
    static class Host extends Component {
        ImageObserver last;
        public int checkImage(Image img, int w, int h, ImageObserver observer) {
            if (w == 11) return ImageObserver.ERROR | ImageObserver.ABORT;
            if (w == 12) return ImageObserver.ABORT;
            if (w == 13) return ImageObserver.FRAMEBITS;
            return 0;
        }
        public boolean prepareImage(Image img, int w, int h, ImageObserver observer) {
            last = observer;
            if (w == 14) observer.imageUpdate(img, ImageObserver.ALLBITS, 0, 0, w, h);
            return w == 15;
        }
    }
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }
    public static void main(String[] args) throws Exception {
        Component target = new Component() {};
        MediaTracker t = new MediaTracker(target);
        check(t.checkAll() && t.checkID(1) && !t.waitForAll(1) && !t.waitForID(0, 1));
        check(t.statusAll(true) == 0 && !t.isErrorAny() && t.getErrorsAny() == null);
        Image a = new BufferedImage(4, 6, BufferedImage.TYPE_INT_ARGB);
        Image b = new BufferedImage(2, 2, BufferedImage.TYPE_INT_RGB);
        t.addImage(a, 42);
        t.addImage(a, 42, 0, -3);
        t.addImage(a, 42);
        t.addImage(a, 7);
        t.addImage(b, -7);
        check(t.checkAll(true) && t.statusAll(false) == MediaTracker.COMPLETE);
        t.waitForAll();
        t.waitForID(-7);
        check(t.waitForID(42, 1) && t.waitForAll(1));
        t.removeImage(a, 42, -1, -1);
        check(t.statusID(42, false) == MediaTracker.COMPLETE);
        t.removeImage(a, 42);
        check(t.statusID(42, true) == 0 && t.statusID(7, false) == MediaTracker.COMPLETE);
        t.removeImage(a);
        check(t.statusID(7, false) == 0 && t.statusID(-7, false) == MediaTracker.COMPLETE);
        t.removeImage(b);
        check(t.statusAll(false) == 0);
        Image scaled = a.getScaledInstance(2, 3, Image.SCALE_FAST);
        t.addImage(scaled, 1);
        check(t.waitForID(1, 5000) && t.checkID(1));
        check(scaled.getWidth(null) == 2 && scaled.getHeight(null) == 3);
        t.removeImage(scaled);
        Image broken = Toolkit.getDefaultToolkit().createImage(new byte[] {1, 2, 3});
        t.addImage(broken, 2);
        check(!t.waitForAll(5000) && t.isErrorID(2));
        check(t.getErrorsID(2)[0] == broken);
        System.out.println("ready");

        Host provider = new Host();
        MediaTracker u = new MediaTracker(provider);
        u.addImage(a, 5, 11, 2);
        u.addImage(b, -1, 11, 3);
        u.addImage(a, 1, 12, 4);
        u.addImage(b, 1, 13, 5);
        check(u.isErrorAny() && u.isErrorID(-1) && !u.isErrorID(1));
        Object[] errors = u.getErrorsAny();
        check(errors.length == 2 && errors[0] == b && errors[1] == a);
        check(u.getErrorsID(1) == null && u.getErrorsID(5)[0] == a);
        check(u.checkAll() && u.statusAll(false) == 14 && u.statusID(1, false) == 10);
        check(!u.waitForID(5, 5));
        System.out.println("errors");
        u.addImage(a, 9, 14, 6);
        check(!u.checkID(9) && u.checkID(9, true));
        u.addImage(a, 10, 15, 1);
        check(u.waitForID(10, 10));
        u.addImage(b, 11, 16, 1);
        check(u.statusID(11, true) == MediaTracker.LOADING);
        check(provider.last.imageUpdate(b, ImageObserver.SOMEBITS, 0, 0, 1, 1));
        u.removeImage(b, 11);
        check(!provider.last.imageUpdate(b, ImageObserver.ALLBITS, 0, 0, 1, 1));
        System.out.println("callbacks");
    }
}
