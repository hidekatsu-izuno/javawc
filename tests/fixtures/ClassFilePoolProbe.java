import java.lang.classfile.BootstrapMethodEntry;
import java.lang.classfile.TypeKind;
import java.lang.classfile.constantpool.ClassEntry;
import java.lang.classfile.constantpool.ConstantDynamicEntry;
import java.lang.classfile.constantpool.ConstantPoolBuilder;
import java.lang.classfile.constantpool.ConstantPoolException;
import java.lang.classfile.constantpool.ConstantValueEntry;
import java.lang.classfile.constantpool.DoubleEntry;
import java.lang.classfile.constantpool.FieldRefEntry;
import java.lang.classfile.constantpool.FloatEntry;
import java.lang.classfile.constantpool.IntegerEntry;
import java.lang.classfile.constantpool.InterfaceMethodRefEntry;
import java.lang.classfile.constantpool.InvokeDynamicEntry;
import java.lang.classfile.constantpool.LoadableConstantEntry;
import java.lang.classfile.constantpool.LongEntry;
import java.lang.classfile.constantpool.MethodHandleEntry;
import java.lang.classfile.constantpool.MethodRefEntry;
import java.lang.classfile.constantpool.MethodTypeEntry;
import java.lang.classfile.constantpool.ModuleEntry;
import java.lang.classfile.constantpool.NameAndTypeEntry;
import java.lang.classfile.constantpool.PackageEntry;
import java.lang.classfile.constantpool.PoolEntry;
import java.lang.classfile.constantpool.StringEntry;
import java.lang.classfile.constantpool.Utf8Entry;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.DirectMethodHandleDesc;
import java.lang.constant.DynamicCallSiteDesc;
import java.lang.constant.DynamicConstantDesc;
import java.lang.constant.MethodHandleDesc;
import java.lang.constant.MethodTypeDesc;
import java.lang.constant.ModuleDesc;
import java.lang.constant.PackageDesc;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;

public final class ClassFilePoolProbe {
    public static void main(String[] args) {
        // 1. ConstantPoolException constructors & hierarchy
        Throwable cause = new RuntimeException("root");
        ConstantPoolException e0 = new ConstantPoolException();
        ConstantPoolException e1 = new ConstantPoolException("bad index");
        ConstantPoolException e2 = new ConstantPoolException(cause);
        ConstantPoolException e3 = new ConstantPoolException("wrapped", cause);
        System.out.println("cpe " + (e0 instanceof IllegalArgumentException)
            + "/" + e0.getMessage() + "/" + e0.getCause()
            + "/" + e1.getMessage() + "/" + (e2.getCause() == cause)
            + "/" + e2.getMessage() + "/" + e3.getMessage() + "/" + (e3.getCause() == cause));

        // 2. Empty ConstantPoolBuilder
        ConstantPoolBuilder cpb = ConstantPoolBuilder.of();
        ConstantPoolBuilder other = ConstantPoolBuilder.of();
        System.out.println("empty " + cpb.size() + "/" + cpb.bootstrapMethodCount()
            + "/" + cpb.iterator().hasNext()
            + "/" + cpb.canWriteDirect(cpb)
            + "/" + cpb.canWriteDirect(other));
        try {
            cpb.canWriteDirect(null);
            System.out.println("canWriteDirect-null unexpected");
        } catch (NullPointerException e) {
            System.out.println("canWriteDirect-null NPE");
        }

        // 3. Utf8, Class, Primitive, String entries & deduplication
        Utf8Entry u1 = cpb.utf8Entry("hello");
        Utf8Entry u1Dup = cpb.utf8Entry("hello");
        Utf8Entry uClassDesc = cpb.utf8Entry(ConstantDescs.CD_String);
        MethodTypeDesc intToVoid = MethodTypeDesc.of(ConstantDescs.CD_void, ConstantDescs.CD_int);
        Utf8Entry uMtd = cpb.utf8Entry(intToVoid);
        System.out.println("utf8 " + (u1 == u1Dup) + "/" + u1.tag() + "/" + u1.width()
            + "/" + (u1.constantPool() == cpb) + "/" + u1.stringValue()
            + "/" + uClassDesc.stringValue() + "/" + uMtd.stringValue());

        ClassEntry cStr = cpb.classEntry(ConstantDescs.CD_String);
        ClassEntry cStrDup = cpb.classEntry(cpb.utf8Entry("java/lang/String"));
        ClassEntry cArr = cpb.classEntry(ConstantDescs.CD_int.arrayType());
        System.out.println("class " + (cStr == cStrDup) + "/" + cStr.tag() + "/" + cStr.width()
            + "/" + cStr.asInternalName() + "/" + cStr.asSymbol().descriptorString()
            + "/" + cArr.asInternalName() + "/" + cArr.asSymbol().descriptorString());
        try {
            cpb.classEntry(ConstantDescs.CD_int);
            System.out.println("primClass/accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("primClass/IAE");
        }

        IntegerEntry ie = cpb.intEntry(42);
        FloatEntry fe = cpb.floatEntry(1.5f);
        LongEntry le = cpb.longEntry(1234567890123L);
        DoubleEntry de = cpb.doubleEntry(2.5d);
        StringEntry se = cpb.stringEntry("world");
        System.out.println("lit "
            + (ie == cpb.intEntry(42)) + "/" + ie.tag() + "/" + ie.width() + "/" + ie.intValue() + "/" + ie.typeKind() + "/" + ie.constantValue()
            + "|" + (fe == cpb.floatEntry(1.5f)) + "/" + fe.tag() + "/" + fe.width() + "/" + fe.floatValue() + "/" + fe.typeKind()
            + "|" + (le == cpb.longEntry(1234567890123L)) + "/" + le.tag() + "/" + le.width() + "/" + le.longValue() + "/" + le.typeKind()
            + "|" + (de == cpb.doubleEntry(2.5d)) + "/" + de.tag() + "/" + de.width() + "/" + de.doubleValue() + "/" + de.typeKind()
            + "|" + (se == cpb.stringEntry(cpb.utf8Entry("world"))) + "/" + se.tag() + "/" + se.width() + "/" + se.stringValue() + "/" + se.equalsString("world"));

        // 4. MethodTypeEntry
        MethodTypeEntry mte = cpb.methodTypeEntry(intToVoid);
        MethodTypeEntry mteDup = cpb.methodTypeEntry(uMtd);
        MethodTypeDesc voidOnly = ConstantDescs.MTD_void;
        System.out.println("mte " + (mte == mteDup) + "/" + mte.tag() + "/" + mte.width()
            + "/" + mte.typeKind() + "/" + mte.descriptor().stringValue()
            + "/" + mte.asSymbol().equals(intToVoid)
            + "/" + mte.constantValue().equals(intToVoid)
            + "/" + mte.matches(intToVoid) + "/" + mte.matches(voidOnly));

        // 5. ModuleEntry & ModuleDesc
        ModuleDesc md = ModuleDesc.of("java.base");
        ModuleDesc mdOther = ModuleDesc.of("java.sql");
        ModuleEntry mod = cpb.moduleEntry(md);
        ModuleEntry modDup = cpb.moduleEntry(cpb.utf8Entry("java.base"));
        System.out.println("mod " + (mod == modDup) + "/" + mod.tag() + "/" + mod.width()
            + "/" + mod.name().stringValue() + "/" + mod.asSymbol().name()
            + "/" + mod.asSymbol().equals(md)
            + "/" + mod.matches(md) + "/" + mod.matches(mdOther));
        for (String badMod : new String[] { "", "bad:mod", "bad@mod" }) {
            try {
                ModuleDesc.of(badMod);
                System.out.println("badMod/accepted");
            } catch (IllegalArgumentException expected) {
                System.out.println("badMod/IAE");
            }
        }

        // 6. PackageEntry & PackageDesc
        PackageDesc pd = PackageDesc.of("java.lang");
        PackageDesc pdInt = PackageDesc.ofInternalName("java/lang");
        PackageDesc pdEmpty = PackageDesc.of("");
        PackageDesc pdUtil = PackageDesc.of("java.util");
        PackageEntry pkg = cpb.packageEntry(pd);
        PackageEntry pkgDup = cpb.packageEntry(cpb.utf8Entry("java/lang"));
        System.out.println("pkg " + (pkg == pkgDup) + "/" + pkg.tag() + "/" + pkg.width()
            + "/" + pkg.name().stringValue() + "/" + pd.name() + "/" + pd.internalName()
            + "/" + pd.equals(pdInt) + "/" + pdEmpty.name() + "/" + pdEmpty.internalName()
            + "/" + pkg.asSymbol().equals(pd)
            + "/" + pkg.matches(pd) + "/" + pkg.matches(pdUtil));
        for (String badPkg : new String[] { "a/b", ".a", "a.", "a..b" }) {
            try {
                PackageDesc.of(badPkg);
                System.out.println("badPkg/accepted");
            } catch (IllegalArgumentException expected) {
                System.out.println("badPkg/IAE");
            }
        }

        // 7. MemberRef & MethodHandle entries
        NameAndTypeEntry natField = cpb.nameAndTypeEntry("value", ConstantDescs.CD_int);
        FieldRefEntry fre = cpb.fieldRefEntry(ConstantDescs.CD_String, "value", ConstantDescs.CD_int);
        MethodTypeDesc intZero = MethodTypeDesc.of(ConstantDescs.CD_int);
        MethodRefEntry mre = cpb.methodRefEntry(ConstantDescs.CD_String, "length", intZero);
        InterfaceMethodRefEntry imre = cpb.interfaceMethodRefEntry(ConstantDescs.CD_List, "size", intZero);
        DirectMethodHandleDesc dmhd = MethodHandleDesc.ofMethod(
            DirectMethodHandleDesc.Kind.VIRTUAL, ConstantDescs.CD_String, "length", intZero);
        MethodHandleEntry mhe = cpb.methodHandleEntry(dmhd);
        System.out.println("mem " + natField.tag() + "/" + fre.tag() + "/" + fre.typeSymbol().descriptorString()
            + "/" + mre.tag() + "/" + mre.typeSymbol().descriptorString()
            + "/" + imre.tag() + "/" + imre.typeSymbol().descriptorString()
            + "/" + mhe.tag() + "/" + mhe.kind() + "/" + mhe.asSymbol().equals(dmhd)
            + "/" + mhe.constantValue().equals(dmhd));

        // 8. BootstrapMethodEntry, ConstantDynamicEntry, InvokeDynamicEntry.asSymbol()
        ConstantDynamicEntry cdeTrue = cpb.constantDynamicEntry(ConstantDescs.TRUE);
        DynamicConstantDesc<?> cdeSym = cdeTrue.asSymbol();
        System.out.println("condy " + cdeTrue.tag() + "/" + cdeTrue.width()
            + "/" + cdeTrue.typeSymbol().descriptorString() + "/" + cdeTrue.typeKind()
            + "/" + cdeSym.constantName() + "/" + cdeSym.constantType().descriptorString()
            + "/" + cdeSym.bootstrapMethod().equals(ConstantDescs.BSM_GET_STATIC_FINAL)
            + "/" + ConstantDescs.BSM_GET_STATIC_FINAL.equals(cdeSym.bootstrapMethod())
            + "/" + (ConstantDescs.BSM_GET_STATIC_FINAL.hashCode() == cdeSym.bootstrapMethod().hashCode())
            + "/" + ConstantDescs.BSM_INVOKE.equals(cdeSym.bootstrapMethod())
            + "/" + cdeSym.bootstrapArgsList().size()
            + "/" + cdeSym.bootstrapArgsList().get(0).equals(ConstantDescs.CD_Boolean)
            + "/" + (cdeTrue.constantValue() instanceof DynamicConstantDesc<?>));

        BootstrapMethodEntry bsmLong = cpb.bsmEntry(ConstantDescs.BSM_CLASS_DATA, List.of());
        ConstantDynamicEntry cdeLong = cpb.constantDynamicEntry(
            bsmLong, cpb.nameAndTypeEntry("_", ConstantDescs.CD_long));
        System.out.println("condyLong " + cdeLong.tag() + "/" + cdeLong.width()
            + "/" + cdeLong.typeKind() + "/" + (cdeLong.bootstrap() == bsmLong)
            + "/" + (cdeLong.bootstrapMethodIndex() == bsmLong.bsmIndex()));

        DirectMethodHandleDesc callSiteBsm = ConstantDescs.ofCallsiteBootstrap(
            ClassDesc.of("demo.Boot"), "link", ConstantDescs.CD_CallSite, ConstantDescs.CD_String, ConstantDescs.CD_int);
        DynamicCallSiteDesc dcsd = DynamicCallSiteDesc.of(callSiteBsm, "run", intToVoid, "tag", 7);
        InvokeDynamicEntry indy = cpb.invokeDynamicEntry(dcsd);
        DynamicCallSiteDesc indySym = indy.asSymbol();
        System.out.println("indy " + indy.tag() + "/" + indy.width()
            + "/" + indy.typeSymbol().equals(intToVoid)
            + "/" + indySym.invocationName()
            + "/" + indySym.invocationType().equals(intToVoid)
            + "/" + indySym.bootstrapMethod().equals(callSiteBsm)
            + "/" + indySym.bootstrapArgs().length
            + "/" + indySym.equals(dcsd)
            + "/" + (cpb.bootstrapMethodEntry(indy.bootstrapMethodIndex()) == indy.bootstrap()));

        // 9. constantValueEntry & loadableConstantEntry
        ConstantValueEntry cve = cpb.constantValueEntry(42);
        LoadableConstantEntry lce = cpb.loadableConstantEntry(ConstantDescs.CD_String);
        System.out.println("dispatch " + (cve == ie) + "/" + (lce == cStr));
        try {
            cpb.constantValueEntry(ConstantDescs.CD_String);
            System.out.println("badCve/accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("badCve/IAE");
        }
        try {
            cpb.loadableConstantEntry(ConstantDescs.CD_int);
            System.out.println("badLce/accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("badLce/IAE");
        }

        // 10. entryByIndex checks & ConstantPool.iterator()
        System.out.println("byIndex " + (cpb.entryByIndex(ie.index(), IntegerEntry.class) == ie)
            + "/" + (cpb.entryByIndex(mte.index(), MethodTypeEntry.class) == mte));
        for (int badIdx : new int[] { 0, -1, le.index() + 1, de.index() + 1, cpb.size() }) {
            try {
                cpb.entryByIndex(badIdx);
                System.out.println("badIdx/accepted");
            } catch (ConstantPoolException expected) {
                System.out.println("badIdx/CPE");
            }
        }
        try {
            cpb.entryByIndex(ie.index(), StringEntry.class);
            System.out.println("wrongType/accepted");
        } catch (ConstantPoolException expected) {
            System.out.println("wrongType/CPE");
        }
        try {
            cpb.bootstrapMethodEntry(cpb.bootstrapMethodCount());
            System.out.println("badBsm/accepted");
        } catch (ConstantPoolException expected) {
            System.out.println("badBsm/CPE");
        }

        int widthSum = 0;
        boolean allValid = true;
        Iterator<PoolEntry> it = cpb.iterator();
        while (it.hasNext()) {
            PoolEntry entry = it.next();
            widthSum += entry.width();
            if (entry.constantPool() != cpb || cpb.entryByIndex(entry.index()) != entry) {
                allValid = false;
            }
        }
        System.out.println("iter " + allValid + "/" + (widthSum + 1 == cpb.size()));
        try {
            it.next();
            System.out.println("iterEnd/accepted");
        } catch (NoSuchElementException expected) {
            System.out.println("iterEnd/NSEE");
        }

        // 11. Cross-pool cloning
        ClassEntry cStr2 = other.classEntry(cStr.name());
        MethodTypeEntry mte2 = other.methodTypeEntry(mte.descriptor());
        ModuleEntry mod2 = other.moduleEntry(mod.name());
        PackageEntry pkg2 = other.packageEntry(pkg.name());
        BootstrapMethodEntry bsm2 = other.bsmEntry(indy.bootstrap().bootstrapMethod(), indy.bootstrap().arguments());
        System.out.println("clone " + (cStr2.constantPool() == other) + "/" + cStr2.equals(cStr)
            + "/" + (mte2.constantPool() == other) + "/" + mte2.equals(mte)
            + "/" + (mod2.constantPool() == other) + "/" + mod2.equals(mod)
            + "/" + (pkg2.constantPool() == other) + "/" + pkg2.equals(pkg)
            + "/" + (bsm2.constantPool() == other) + "/" + bsm2.equals(indy.bootstrap()));
    }
}
