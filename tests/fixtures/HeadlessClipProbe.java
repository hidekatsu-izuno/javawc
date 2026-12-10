import java.awt.*;
import java.awt.image.*;
public final class HeadlessClipProbe {
    private static void show(Graphics g, int i) {
        Shape clip=g.getClip();
        Rectangle dest=new Rectangle(1,2,3,4);
        System.out.println(i+":"+clip+":"+(clip==null?"null":clip.getClass().getName())+":"+g.getClipBounds()+":"+g.getClipBounds(dest)+":"+(g.getClipBounds(dest)==dest));
        try { System.out.println("null:"+g.getClipBounds(null)); }
        catch(Exception e) { System.out.println(e.getClass().getName()+":"+e.getMessage()); }
    }
    public static void main(String[] args) {
        BufferedImage img = new BufferedImage(4,4,BufferedImage.TYPE_INT_ARGB);
        Graphics g=img.getGraphics();
        show(g,0);
        g.setClip(2,2,3,3);
        show(g,1);
        g.translate(1,-2);
        show(g,2);
        g.clipRect(0,0,3,4);
        show(g,3);
        g.clipRect(0,0,-1,2);
        show(g,4);
        g.setClip(1,1,-2,2);
        show(g,5);
        g.setClip((Shape)null);
        show(g,6);
        g.setClip(new Rectangle(2,2,3,3));
        show(g,7);
        Graphics view=g.create(1,2,4,3);
        show(view,8);
        Rectangle bounds = new Rectangle(1, 2, 3, 4);
        Rectangle other = new Rectangle(0, 3, 3, 4);
        Rectangle intersection = bounds.intersection(other);
        System.out.println("geometry:" + bounds.intersects(other) + ":" + intersection
                + ":" + intersection.x + ":" + intersection.y + ":" + intersection.width + ":" + intersection.height
                + ":" + intersection.contains(2, 3) + ":" + intersection.contains(3.0, 3.0));
        Graphics paint = img.getGraphics();
        paint.setClip(1, 1, 2, 2);
        paint.translate(-1, 0);
        paint.setColor(Color.RED);
        paint.fillRect(-2, -2, 6, 6);
        Graphics nested = paint.create(2, 1, 1, 2);
        nested.setColor(Color.BLUE);
        nested.fillRect(-1, -1, 4, 4);
        nested.dispose();
        paint.dispose();
        System.out.printf("pixels:%08x:%08x:%08x:%08x%n",
                img.getRGB(0, 0), img.getRGB(1, 1), img.getRGB(2, 2), img.getRGB(3, 3));
    }
}
