import java.lang.classfile.*;
import java.lang.constant.*;
import java.util.Arrays;
import java.util.List;
import static java.lang.classfile.ClassFile.*;
import static java.lang.constant.ConstantDescs.*;

public class StructuredCodeProbe {
    static final int FLAGS=ACC_PUBLIC|ACC_STATIC;
    static final MethodTypeDesc UNARY=MethodTypeDesc.of(CD_int,CD_int);
    static void check(boolean condition) {
        if(!condition) throw new AssertionError();
    }
    public static void main(String[] args) {
        ClassFile cf=ClassFile.of();
        byte[] bytes=cf.build(ClassDesc.of("StructuredMath"), b->{
            b.withMethodBody("choose",UNARY,FLAGS,c->{
                c.iload(0).ifThenElse(t->{
                    check(t!=c && t.constantPool()==c.constantPool() && t.parameterSlot(0)==0);
                    check(t.startLabel()!=t.endLabel() && t.endLabel()!=t.breakLabel());
                    check(t.allocateLocal(TypeKind.LONG)==1);
                    t.block(n->{
                        check(n.allocateLocal(TypeKind.INT)==3);
                        check(n.iconst_1()==n);
                    });
                },f->{
                    check(f.allocateLocal(TypeKind.INT)==1);
                    f.iconst_2();
                }).ireturn();
                check(c.allocateLocal(TypeKind.INT)==1);
            });
            b.withMethodBody("sign",UNARY,FLAGS,c->{
                c.iload(0).ifThen(Opcode.IFLT,t->t.iconst_m1().ireturn());
                c.iload(0).iconst_0().ifThenElse(Opcode.IF_ICMPEQ,
                    t->t.iconst_0().ireturn(),f->f.iconst_1().ireturn());
            });
            b.withMethodBody("early",UNARY,FLAGS,c->{
                c.block(block->{
                    block.iload(0).ifThen(t->t.goto_(block.breakLabel()));
                    block.iconst_3().ireturn();
                }).iconst_4().ireturn();
            });
            b.withMethodBody("divide",UNARY,FLAGS,c->{
                c.trying(t->t.bipush(12).iload(0).idiv(),
                    catches->catches.catching(ClassDesc.of("java.lang.ArithmeticException"),
                        h->h.pop().iconst_m1()));
                c.ireturn();
            });
            b.withMethodBody("multi",UNARY,FLAGS,c->{
                c.trying(t->t.bipush(18).iload(0).idiv().ireturn(),
                    catches->catches.catchingMulti(List.of(ClassDesc.of("java.lang.ArithmeticException"),
                        ClassDesc.of("java.lang.NullPointerException")),h->h.pop().iconst_5().ireturn())
                        .catchingAll(h->h.pop().iconst_0().ireturn()));
            });
        });
        System.out.println(Arrays.toString(bytes));
        System.out.println(cf.verify(bytes).size());
        try {
            cf.build(ClassDesc.of("Empty"),b->b.withMethodBody("bad",UNARY,FLAGS,
                c->c.trying(t->{},h->{})));
        } catch(IllegalArgumentException e){System.out.println("empty");}
        try {
            cf.build(ClassDesc.of("Invalid"),b->b.withMethodBody("bad",UNARY,FLAGS,
                c->c.ifThen(Opcode.GOTO,t->t.nop())));
        } catch(IllegalArgumentException e){System.out.println("opcode");}
        try {
            cf.build(ClassDesc.of("Duplicate"),b->b.withMethodBody("bad",UNARY,FLAGS,
                c->c.trying(t->t.iconst_1().ireturn(),h->h
                    .catching(ClassDesc.of("java.lang.Exception"),k->k.pop().iconst_0().ireturn())
                    .catching(ClassDesc.of("java.lang.Exception"),k->k.pop().iconst_2().ireturn()))));
        } catch(IllegalArgumentException e){System.out.println("duplicate");}
    }
}
