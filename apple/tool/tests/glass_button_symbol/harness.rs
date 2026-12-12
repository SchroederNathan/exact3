pub(crate) const GLASS_SYMBOL_HARNESS: &str = r##"
import Foundation
import UIKit

@MainActor @inline(__always)
func isHiddenMaterialChildHook(_ view: SessionView, _ id: UInt32) -> Bool {
  view.isHiddenMaterialChild(id)
}

func stringBytes(_ read: (UnsafeMutablePointer<Int>) -> UnsafePointer<UInt8>?) -> String {
  var count = 0
  return String(decoding: UnsafeBufferPointer(start: read(&count), count: count), as: UTF8.self)
}

func exact_snapshot_side_text(
  _ raw: UnsafeRawPointer?, _ table: UInt32, _ id: UInt64, _ count: UnsafeMutablePointer<Int>?
) -> UnsafePointer<UInt8>? {
  count?.pointee = 0
  return nil
}

enum SceneTable: UInt32 {
  case material = 1, textcolour = 2, textstyle = 3, imagesource = 4, imagestyle = 5,
    chrome = 6, chromeitem = 7, covered = 8, slop = 9
}

enum SceneFlag {
  static let pressable: UInt32 = 1 << 0
  static let disabled: UInt32 = 1 << 1
}

struct ExactSceneNode {
  var node: UInt32
  var generation: UInt32 = 1
  var flags: UInt32 = 0
}

struct ExactSceneMaterial {
  var node: UInt32
  var material: UInt32 = 0
  var group: UInt32 = 0
  var group_spacing: Float = 0
  var interactive: UInt32 = 0
  var tinted: UInt32 = 0
  var tint_light: UInt32 = 0
  var tint_dark: UInt32 = 0
  var button_style: UInt32 = 0
}

struct ExactSceneTextColour {
  var light: UInt32
  var dark: UInt32
}

struct ExactSceneTextStyle {
  var weight: UInt32 = 0
}

struct ExactSceneImageSource {
  var node: UInt32
  var kind: UInt32
}

struct ExactSceneImageStyle {
  var node: UInt32
  var fit: UInt32 = 0
  var tint: UInt32 = 0
  var light: UInt32 = 0
  var dark: UInt32 = 0
}

struct ExactSceneChrome {
  var node: UInt32
  var bar: UInt32 = 0
  var mode: UInt32 = 0
  var large: UInt32 = 0
  var scroll: UInt32 = 0
  var header: UInt32 = 0
}

struct ExactSceneChromeItem {
  var node: UInt32
  var route: UInt32
  var header: UInt32
  var ordinal: UInt32
  var flags: UInt32
}

struct ExactSceneCovered {
  var node: UInt32
  var whole: UInt32
}

struct ExactSceneSlop {
  var top: Float = 0
  var left: Float = 0
  var bottom: Float = 0
  var right: Float = 0
}

struct ExactSceneEntry {
  var visit: UInt64
  var node: UInt32
  var outlet: UInt32
  var column: UInt32 = 0
}

struct CompiledNodePayload: Decodable {
  let id: UInt32
  let parent: Int64
  let children: [UInt32]
  let flags: UInt32
  let button_style: UInt32
  let text: String?
  let font: Float?
  let weight: UInt32?
  let text_colour: [UInt32]?
  let image_kind: UInt32?
  let image_source: String?
  let image_tint: [UInt32]?
}

struct CompiledSnapshotPayload: Decodable {
  let ids: [String: UInt32]
  let nodes: [CompiledNodePayload]
}

final class FakeModals {
  var navigation: [UInt32: UINavigationController] = [:]
}

final class Snapshot {
  let raw = UnsafeMutableRawPointer.allocate(byteCount: 1, alignment: 1)
  deinit { raw.deallocate() }
  var all: [UInt32] = []
  var nodes: [UInt32: ExactSceneNode] = [:]
  var parents: [UInt32: Int64] = [:]
  var kids: [UInt32: [UInt32]] = [:]
  var texts: [UInt32: String] = [:]
  var fonts: [UInt32: Float] = [:]
  var materials: [UInt32: ExactSceneMaterial] = [:]
  var textColours: [UInt32: ExactSceneTextColour] = [:]
  var textStyles: [UInt32: ExactSceneTextStyle] = [:]
  var imageSources: [UInt32: ExactSceneImageSource] = [:]
  var imageSourceNames: [UInt32: String] = [:]
  var imageStyles: [UInt32: ExactSceneImageStyle] = [:]
  var covered: [UInt32: ExactSceneCovered] = [:]
  var slops: [UInt32: ExactSceneSlop] = [:]

  func addNode(_ id: UInt32, parent: UInt32? = nil, flags: UInt32 = 0) {
    nodes[id] = ExactSceneNode(node: id, flags: flags)
    if !all.contains(id) { all.append(id) }
    if let p = parent {
      parents[id] = Int64(p)
      var list = kids[p] ?? []
      if !list.contains(id) {
        list.append(id)
        kids[p] = list
      }
    } else {
      parents[id] = -1
    }
  }

  func node(_ id: UInt32) -> ExactSceneNode? { nodes[id] }
  func parent(_ id: UInt32) -> Int64 { parents[id] ?? -1 }
  func children(_ id: UInt32) -> [UInt32] { kids[id] ?? [] }
  func text(_ id: UInt32) -> String { texts[id] ?? "" }
  func font(_ id: UInt32) -> Float? { fonts[id] }
  func acceptsTarget(_ id: UInt32, generation: UInt32) -> Bool { true }

  func subtree(_ roots: [UInt32]) -> [UInt32] {
    var stack = Array(roots.reversed())
    var seen = Set<UInt32>()
    var out: [UInt32] = []
    while let id = stack.popLast() {
      if nodes[id] != nil && seen.insert(id).inserted {
        out.append(id)
        stack.append(contentsOf: (kids[id] ?? []).reversed())
      }
    }
    return out
  }

  func row<T>(_ id: UInt32, _ table: SceneTable) -> T? {
    switch table {
    case .material: return materials[id] as? T
    case .textcolour: return textColours[id] as? T
    case .textstyle: return textStyles[id] as? T
    case .imagesource: return imageSources[id] as? T
    case .imagestyle: return imageStyles[id] as? T
    case .covered: return covered[id] as? T
    case .slop: return slops[id] as? T
    case .chrome, .chromeitem: return nil
    }
  }
}

final class SessionView: UIView {
  var snapshot: Snapshot? = Snapshot()
  var views: [UInt32: UIView] = [:]
  var layers: [UInt32: CALayer] = [:]
  var controllers: [UInt64: UIViewController] = [:]
  var navigation: [UInt32: UINavigationController] = [:]
  var viewportOutlet: UInt32?
  let modals = FakeModals()

  func currentImageSource(_ snapshot: Snapshot, _ id: UInt32) -> String {
    snapshot.imageSourceNames[id] ?? ""
  }

  func textStyle(_ id: UInt32) -> ExactSceneTextStyle? {
    snapshot?.row(id, .textstyle)
  }

  func platformFont(_ id: UInt32) -> UIFont {
    let body = UIFont.preferredFont(forTextStyle: .body, compatibleWith: traitCollection)
    let size = snapshot?.font(id).map { CGFloat($0) } ?? body.pointSize
    return UIFont.systemFont(ofSize: size)
  }

  func styleText(_ label: UILabel, _ id: UInt32) {}

  func packedControlColour(_ light: UInt32, _ dark: UInt32) -> UIColor {
    UIColor { traits in
      let packed = traits.userInterfaceStyle == .dark ? dark : light
      return UIColor(
        red: CGFloat((packed >> 24) & 0xFF) / 255.0,
        green: CGFloat((packed >> 16) & 0xFF) / 255.0,
        blue: CGFloat((packed >> 8) & 0xFF) / 255.0,
        alpha: CGFloat(packed & 0xFF) / 255.0)
    }
  }

  func mount(_ id: UInt32, ordering: Bool, framing: Bool) {}
  func entryGroups() -> [UInt32: [ExactSceneEntry]] { [:] }
  func modalEntryGroups() -> [(group: UInt32, outlet: UInt32, presentation: Int, entries: [ExactSceneEntry])] { [] }
  func splitColumnNav(_ outlet: UInt32, _ col: UInt32) -> UINavigationController? { nil }
  func allowZeroScrollSeed() -> Bool { false }
  func worked(_ name: String, _ id: UInt32) {}
  func dispatchPress(_ node: UInt32, generation: UInt32, snapshot: Snapshot) {}
}

@main
@MainActor
struct GlassButtonSymbolMain {
  static func check(_ cond: Bool, _ msg: String) {
    if !cond {
      fputs("FAIL: \(msg)\n", stderr)
      exit(2)
    }
  }

  static func rgba(_ color: UIColor, style: UIUserInterfaceStyle) -> (Int, Int, Int, Int) {
    let resolved = color.resolvedColor(with: UITraitCollection(userInterfaceStyle: style))
    var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
    resolved.getRed(&r, green: &g, blue: &b, alpha: &a)
    return (Int(round(r * 255)), Int(round(g * 255)), Int(round(b * 255)), Int(round(a * 255)))
  }

  static func verifyCompiledPlanSnapshot(at path: String) {
    let data = try! Data(contentsOf: URL(fileURLWithPath: path))
    let payload = try! JSONDecoder().decode(CompiledSnapshotPayload.self, from: data)

    let compiledSession = SessionView(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let snap = compiledSession.snapshot!
    for n in payload.nodes {
      snap.nodes[n.id] = ExactSceneNode(node: n.id, flags: n.flags)
      snap.all.append(n.id)
      snap.parents[n.id] = n.parent
      snap.kids[n.id] = n.children
      if n.button_style != 0 {
        snap.materials[n.id] = ExactSceneMaterial(node: n.id, button_style: n.button_style)
      }
      if let t = n.text { snap.texts[n.id] = t }
      if let f = n.font { snap.fonts[n.id] = f }
      if let w = n.weight { snap.textStyles[n.id] = ExactSceneTextStyle(weight: w) }
      if let tc = n.text_colour, tc.count == 2 {
        snap.textColours[n.id] = ExactSceneTextColour(light: tc[0], dark: tc[1])
      }
      if let k = n.image_kind {
        snap.imageSources[n.id] = ExactSceneImageSource(node: n.id, kind: k)
      }
      if let src = n.image_source {
        snap.imageSourceNames[n.id] = src
      }
      if let tint = n.image_tint, tint.count == 2 {
        snap.imageStyles[n.id] = ExactSceneImageStyle(
          node: n.id, fit: 0, tint: 1, light: tint[0], dark: tint[1])
      }
    }

    let expected24Semibold = UIImage.SymbolConfiguration(pointSize: 24, weight: .semibold)
    let bodyConfig = UIImage.SymbolConfiguration(
      font: UIFont.preferredFont(
        forTextStyle: .body, compatibleWith: compiledSession.traitCollection))

    func mountButtonAndSymbol(_ btnKey: String, _ symKey: String) -> (SceneButton, UIImageView) {
      let btnId = payload.ids[btnKey]!
      let symId = payload.ids[symKey]!
      let btn = SceneButton(type: .system)
      btn.tag = Int(btnId)
      let img = UIImageView()
      img.tag = Int(symId)
      compiledSession.views[btnId] = btn
      compiledSession.views[symId] = img
      btn.addSubview(img)
      compiledSession.addSubview(btn)
      compiledSession.buttonFace(btnId)
      compiledSession.syncMaterialFace(btnId)
      compiledSession.syncMaterialFace(symId)
      return (btn, img)
    }

    // Compiled Case A: direct font-size=24, font-weight=600, -exact-tint-color="#FF0000" on symbol.
    let (directBtn, directImg) = mountButtonAndSymbol("btn-direct", "sym-direct")
    check(directBtn.configuration?.image != nil, "compiled btn-direct must populate configuration.image")
    check(
      directBtn.configuration?.preferredSymbolConfigurationForImage == expected24Semibold,
      "compiled btn-direct must resolve 24pt semibold SymbolConfiguration from real snapshot"
    )
    guard let directFg = directBtn.configuration?.baseForegroundColor else {
      check(false, "compiled btn-direct must populate baseForegroundColor from -exact-tint-color")
      return
    }
    check(rgba(directFg, style: .light) == (255, 0, 0, 255), "compiled btn-direct tint must be red")
    check(directImg.isHidden, "compiled btn-direct child image view must be hidden")

    // Compiled Case B: inherited font-size=24, font-weight=600, color="#FF0000" from glass button.
    let (inheritedBtn, inheritedImg) = mountButtonAndSymbol("btn-inherited", "sym-inherited")
    check(inheritedBtn.configuration?.image != nil, "compiled btn-inherited must populate configuration.image")
    check(
      inheritedBtn.configuration?.preferredSymbolConfigurationForImage == expected24Semibold,
      "compiled btn-inherited must resolve 24pt semibold SymbolConfiguration from inherited button styles"
    )
    guard let inheritedFg = inheritedBtn.configuration?.baseForegroundColor else {
      check(false, "compiled btn-inherited must populate baseForegroundColor from inherited color")
      return
    }
    check(rgba(inheritedFg, style: .light) == (255, 0, 0, 255), "compiled btn-inherited color must be red")
    check(inheritedImg.isHidden, "compiled btn-inherited child image view must be hidden")

    // Compiled Case C: icon (24pt, 600, light-dark tint) + plain text "Add".
    let (labeledBtn, labeledImg) = mountButtonAndSymbol("btn-labeled", "sym-labeled")
    check(labeledBtn.configuration?.image != nil, "compiled btn-labeled image")
    check(labeledBtn.configuration?.title == "Add", "compiled btn-labeled title")
    check(labeledBtn.configuration?.imagePadding == 6, "compiled btn-labeled imagePadding")
    check(labeledBtn.configuration?.preferredSymbolConfigurationForImage == expected24Semibold, "compiled btn-labeled 24pt semibold")
    check(labeledBtn.titleLabel?.font.pointSize != 24, "compiled btn-labeled title must not inherit 24pt")
    guard let labeledFg = labeledBtn.configuration?.baseForegroundColor else { check(false, "compiled btn-labeled fg"); return }
    check(rgba(labeledFg, style: .light) == (255, 0, 0, 255), "compiled btn-labeled light red")
    check(rgba(labeledFg, style: .dark) == (0, 255, 0, 255), "compiled btn-labeled dark green")
    check(labeledImg.isHidden, "compiled btn-labeled child hidden")

    // Compiled Case C2: independently colored blue title + light-dark tinted symbol.
    let (mixedBtn, mixedImg) = mountButtonAndSymbol("btn-mixed", "sym-mixed")
    guard let mixedFg = mixedBtn.configuration?.baseForegroundColor, let imgXform = mixedBtn.configuration?.imageColorTransformer else { check(false, "compiled btn-mixed fg and imageColorTransformer"); return }
    check(rgba(mixedFg, style: .light) == (0, 0, 255, 255), "compiled btn-mixed title blue")
    let resolvedSym = imgXform.transform(mixedFg)
    check(rgba(resolvedSym, style: .light) == (255, 0, 0, 255), "compiled btn-mixed symbol light red")
    check(rgba(resolvedSym, style: .dark) == (0, 255, 0, 255), "compiled btn-mixed symbol dark green")
    check(mixedImg.isHidden, "compiled btn-mixed child hidden")

    // Compiled Case D: plain unauthored glass icon button uses body default and nil foreground.
    let (plainBtn, plainImg) = mountButtonAndSymbol("btn-plain", "sym-plain")
    check(plainBtn.configuration?.image != nil, "compiled btn-plain image")
    check(plainBtn.configuration?.preferredSymbolConfigurationForImage == bodyConfig, "compiled btn-plain body config")
    check(plainBtn.configuration?.baseForegroundColor == nil, "compiled btn-plain nil fg")
    check(plainImg.isHidden, "compiled btn-plain child hidden")

    compiledSession.detachMaterialHost()
    check(directBtn.configuration == nil, "compiled session detach must clear button configuration")
    check(!directImg.isHidden, "compiled session detach must unhide child image view")
  }

  static func main() {
    if CommandLine.arguments.count > 1 {
      verifyCompiledPlanSnapshot(at: CommandLine.arguments[1])
    }

    let session = SessionView(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let snap = session.snapshot!

    // ------------------------------------------------------------------
    // 1. Icon-only Liquid Glass button (`buttonStyle="glass"`, style=9)
    //    sync button BEFORE child SceneImageView is created (order-independent!).
    // ------------------------------------------------------------------
    snap.addNode(10, flags: SceneFlag.pressable)
    snap.addNode(11, parent: 10)
    snap.materials[10] = ExactSceneMaterial(node: 10, button_style: 9)
    snap.imageSources[11] = ExactSceneImageSource(node: 11, kind: 2)
    snap.imageSourceNames[11] = "line.3.horizontal"

    let glassBtn = UIButton(type: .system)
    glassBtn.tag = 10
    session.views[10] = glassBtn
    session.addSubview(glassBtn)

    // Button syncs before child image view exists in session.views:
    session.syncMaterialFace(10)
    check(glassBtn.configuration != nil, "glass icon button must receive UIButton.Configuration")
    check(glassBtn.configuration?.image != nil, "glass icon-only button must populate configuration.image")
    check(glassBtn.configuration?.title == nil, "icon-only glass button must leave configuration.title nil")
    check(glassBtn.configuration?.imagePadding == 0, "icon-only glass button must keep imagePadding == 0")
    let bodyConfig = UIImage.SymbolConfiguration(
      font: UIFont.preferredFont(forTextStyle: .body, compatibleWith: session.traitCollection))
    check(
      glassBtn.configuration?.preferredSymbolConfigurationForImage == bodyConfig,
      "unauthored symbol size must default to body SymbolConfiguration"
    )

    // Child image view is created AFTER button synced, then syncMaterialFace(11) runs:
    let glassImgView = UIImageView(image: UIImage(systemName: "line.3.horizontal"))
    glassImgView.tag = 11
    session.views[11] = glassImgView
    glassBtn.addSubview(glassImgView)
    session.syncMaterialFace(11)
    check(
      glassImgView.isHidden,
      "child symbol image view created after button sync must be hidden by GlassHost"
    )
    check(
      session.isHiddenMaterialChild(11),
      "isHiddenMaterialChild must report true while button owns symbol image"
    )

    // Regression (line 123 retireEffect): owned child symbol view carrying a non-material
    // ExactSceneMaterial row must NOT be unhidden or released when syncMaterialFace(11) runs!
    snap.materials[11] = ExactSceneMaterial(node: 11, material: 0, group: 0, button_style: 0)
    session.syncMaterialFace(11)
    check(
      glassImgView.isHidden && session.isHiddenMaterialChild(11),
      "owned child symbol with non-material ExactSceneMaterial row must stay hidden"
    )
    snap.materials.removeValue(forKey: 11)

    // Chrome.swift coverage pass runs after update(id) and MUST NOT unhide the claimed child view!
    session.applyNavigationChrome(changed: false, coverage: [10, 11])
    check(
      glassImgView.isHidden,
      "Chrome.applyNavigationChrome coverage must keep glass button symbol child hidden"
    )

    // ------------------------------------------------------------------
    // 2. Icon + Title button (`buttonStyle="bordered"`, style=6) with
    //    authored font-size (24), weight (600 = semibold), and ImageStyle tint.
    // ------------------------------------------------------------------
    snap.addNode(20, flags: SceneFlag.pressable)
    snap.addNode(21, parent: 20)
    snap.addNode(22, parent: 20)
    snap.materials[20] = ExactSceneMaterial(node: 20, button_style: 6)
    snap.imageSources[21] = ExactSceneImageSource(node: 21, kind: 2)
    snap.imageSourceNames[21] = "plus"
    snap.fonts[21] = 24
    snap.textStyles[21] = ExactSceneTextStyle(weight: 600)
    snap.imageStyles[21] = ExactSceneImageStyle(
      node: 21, fit: 0, tint: 1, light: 0xFF0000FF, dark: 0x00FF00FF)
    snap.texts[22] = "Add"

    let borderedBtn = UIButton(type: .system)
    borderedBtn.tag = 20
    let borderedImgView = UIImageView(image: UIImage(systemName: "plus"))
    borderedImgView.tag = 21
    session.views[20] = borderedBtn
    session.views[21] = borderedImgView
    borderedBtn.addSubview(borderedImgView)
    session.addSubview(borderedBtn)

    session.syncMaterialFace(21)
    session.syncMaterialFace(20)
    check(borderedBtn.configuration?.image != nil, "bordered icon+title button must populate configuration.image")
    check(borderedBtn.configuration?.title == "Add", "bordered icon+title button must populate configuration.title")
    check(
      borderedBtn.configuration?.imagePadding == 6,
      "icon+title button must set imagePadding = 6; got \(borderedBtn.configuration?.imagePadding ?? -1)"
    )
    let expectedSymConfig = UIImage.SymbolConfiguration(pointSize: 24, weight: .semibold)
    check(
      borderedBtn.configuration?.preferredSymbolConfigurationForImage == expectedSymConfig,
      "authored font-size=24 weight=600 must configure preferredSymbolConfigurationForImage"
    )
    let expectedImg = UIImage(systemName: "plus", withConfiguration: expectedSymConfig)!
    let defaultImg = UIImage(systemName: "plus", withConfiguration: bodyConfig)!
    check(
      borderedBtn.configuration?.image?.size == expectedImg.size
        && expectedImg.size.height > defaultImg.size.height,
      "authored font-size=24 weight=600 must produce larger symbol UIImage"
    )
    guard let tintFg = borderedBtn.configuration?.baseForegroundColor else {
      check(false, "ImageStyle tint must populate baseForegroundColor when TextColour is absent")
      return
    }
    check(rgba(tintFg, style: .light) == (255, 0, 0, 255), "light tint must resolve red")
    check(rgba(tintFg, style: .dark) == (0, 255, 0, 255), "dark tint must resolve green")
    check(borderedImgView.isHidden, "bordered button child symbol image view must be hidden")

    // ExactSceneTextColour on the symbol node takes precedence over ImageStyle tint.
    snap.textColours[21] = ExactSceneTextColour(light: 0x0000FFFF, dark: 0xFFFF00FF)
    session.syncMaterialFace(20)
    guard let inkFg = borderedBtn.configuration?.baseForegroundColor else {
      check(false, "TextColour on symbol node must populate baseForegroundColor")
      return
    }
    check(rgba(inkFg, style: .light) == (0, 0, 255, 255), "light TextColour must resolve blue")
    check(rgba(inkFg, style: .dark) == (255, 255, 0, 255), "dark TextColour must resolve yellow")

    // ------------------------------------------------------------------
    // 3. Icon + Title Liquid Glass button (`buttonStyle="glass"`, style=9)
    //    and non-symbol raster image child (`kind == 0`) stays untouched.
    // ------------------------------------------------------------------
    snap.addNode(25, flags: SceneFlag.pressable)
    snap.addNode(26, parent: 25)
    snap.addNode(27, parent: 25)
    snap.materials[25] = ExactSceneMaterial(node: 25, button_style: 9)
    snap.imageSources[26] = ExactSceneImageSource(node: 26, kind: 2)
    snap.imageSourceNames[26] = "plus"
    snap.texts[27] = "New"

    let glassLabeledBtn = UIButton(type: .system)
    glassLabeledBtn.tag = 25
    let glassLabeledImg = UIImageView(image: UIImage(systemName: "plus"))
    glassLabeledImg.tag = 26
    session.views[25] = glassLabeledBtn
    session.views[26] = glassLabeledImg
    glassLabeledBtn.addSubview(glassLabeledImg)
    session.addSubview(glassLabeledBtn)

    session.syncMaterialFace(25)
    check(glassLabeledBtn.configuration?.image != nil, "glass icon+title button must populate configuration.image")
    check(glassLabeledBtn.configuration?.title == "New", "glass icon+title button must populate configuration.title")
    check(glassLabeledBtn.configuration?.imagePadding == 6, "glass icon+title button must set imagePadding = 6")
    check(glassLabeledImg.isHidden, "glass icon+title button must hide child symbol image view")

    snap.addNode(30, flags: SceneFlag.pressable)
    snap.addNode(31, parent: 30)
    snap.addNode(32, parent: 30)
    snap.materials[30] = ExactSceneMaterial(node: 30, button_style: 9)
    snap.imageSources[31] = ExactSceneImageSource(node: 31, kind: 0)
    snap.imageSourceNames[31] = "https://example.com/icon.png"
    snap.texts[32] = "Raster"

    let rasterBtn = UIButton(type: .system)
    rasterBtn.tag = 30
    let rasterImgView = UIImageView()
    rasterImgView.tag = 31
    session.views[30] = rasterBtn
    session.views[31] = rasterImgView
    rasterBtn.addSubview(rasterImgView)
    session.addSubview(rasterBtn)

    session.syncMaterialFace(30)
    check(rasterBtn.configuration?.image == nil, "non-symbol raster image must not populate configuration.image")
    check(rasterBtn.configuration?.title == "Raster", "raster button keeps title")
    check(!rasterImgView.isHidden, "non-symbol raster image view must stay visible")

    // ------------------------------------------------------------------
    // 4. Dynamic swap of child symbol node (11 -> 12) restores old child
    //    visibility and hides new child.
    // ------------------------------------------------------------------
    snap.addNode(12, parent: 10)
    snap.kids[10] = [12]
    snap.parents[11] = -1
    snap.imageSources[12] = ExactSceneImageSource(node: 12, kind: 2)
    snap.imageSourceNames[12] = "checkmark"
    let swapImgView = UIImageView(image: UIImage(systemName: "checkmark"))
    swapImgView.tag = 12
    session.views[12] = swapImgView
    glassBtn.addSubview(swapImgView)

    session.syncMaterialFace(10)
    check(!glassImgView.isHidden, "replaced old symbol image view must be unhidden")
    check(!session.isHiddenMaterialChild(11), "replaced old symbol image must not remain tracked")
    check(swapImgView.isHidden, "new symbol image view must be hidden")
    check(glassBtn.configuration?.image != nil, "swapped symbol button must keep configuration.image")

    // ------------------------------------------------------------------
    // 5. Removing buttonStyle restores child image visibility and clears
    //    button.configuration via prepareButtonMaterial + syncMaterialFace.
    // ------------------------------------------------------------------
    snap.materials.removeValue(forKey: 10)
    session.prepareButtonMaterial(10)
    session.syncMaterialFace(10)
    check(glassBtn.configuration == nil, "removing buttonStyle must clear button.configuration")
    check(!swapImgView.isHidden, "removing buttonStyle must restore child image view isHidden = false")
    check(!session.isHiddenMaterialChild(12), "removing buttonStyle must clear hidden child tracking")
    session.applyNavigationChrome(changed: false, coverage: [10, 12])
    check(!swapImgView.isHidden, "Chrome coverage must leave unstyled button child visible")

    // ------------------------------------------------------------------
    // 6. Chrome covered-node guard: releasing a child covered by native
    //    chrome (`ExactSceneCovered.whole == 1`) MUST NOT unhide it!
    // ------------------------------------------------------------------
    snap.addNode(60, flags: SceneFlag.pressable)
    snap.addNode(61, parent: 60)
    snap.materials[60] = ExactSceneMaterial(node: 60, button_style: 9)
    snap.imageSources[61] = ExactSceneImageSource(node: 61, kind: 2)
    snap.imageSourceNames[61] = "bell"
    snap.covered[61] = ExactSceneCovered(node: 61, whole: 1)

    let coveredBtn = UIButton(type: .system)
    coveredBtn.tag = 60
    let coveredImg = UIImageView(image: UIImage(systemName: "bell"))
    coveredImg.tag = 61
    session.views[60] = coveredBtn
    session.views[61] = coveredImg
    coveredBtn.addSubview(coveredImg)
    session.addSubview(coveredBtn)

    session.syncMaterialFace(60)
    check(coveredImg.isHidden, "setup for Chrome-covered child")

    // Removing buttonStyle while node 61 is Chrome-covered must keep coveredImg hidden!
    snap.materials.removeValue(forKey: 60)
    session.prepareButtonMaterial(60)
    session.syncMaterialFace(60)
    check(coveredBtn.configuration == nil, "covered button style removal clears configuration")
    check(
      coveredImg.isHidden,
      "releasing a Chrome-covered child symbol must keep isHidden = true"
    )

    // Re-style button 60 and also test covered child under detachMaterialHost:
    snap.materials[60] = ExactSceneMaterial(node: 60, button_style: 9)
    session.syncMaterialFace(60)
    check(coveredImg.isHidden && coveredBtn.configuration != nil, "re-styled covered button")

    // ------------------------------------------------------------------
    // 7. Row recycling (`resetRecycledMaterialView`) restores isHidden = false
    //    regardless of whether button or child image detaches first!
    // ------------------------------------------------------------------
    // Order A: button (20) detached and reset before child image (21).
    let recycledBtnA = session.views.removeValue(forKey: 20)!
    session.resetRecycledMaterialView(20, recycledBtnA)
    let recycledImgA = session.views.removeValue(forKey: 21)!
    session.resetRecycledMaterialView(21, recycledImgA)
    check((recycledBtnA as? UIButton)?.configuration == nil, "recycle order A must clear configuration")
    check(!recycledImgA.isHidden, "recycle order A must restore child image isHidden = false")

    // Order B: child image (41) detached and reset BEFORE button (40), even if node 41 was covered.
    snap.addNode(40, flags: SceneFlag.pressable)
    snap.addNode(41, parent: 40)
    snap.materials[40] = ExactSceneMaterial(node: 40, button_style: 9)
    snap.imageSources[41] = ExactSceneImageSource(node: 41, kind: 2)
    snap.imageSourceNames[41] = "star.fill"
    snap.covered[41] = ExactSceneCovered(node: 41, whole: 1)
    let btnB = UIButton(type: .system)
    let imgB = UIImageView(image: UIImage(systemName: "star.fill"))
    session.views[40] = btnB
    session.views[41] = imgB
    btnB.addSubview(imgB)
    session.syncMaterialFace(40)
    check(imgB.isHidden && btnB.configuration?.image != nil, "setup for recycle order B")

    let detachedImgB = session.views.removeValue(forKey: 41)!
    session.resetRecycledMaterialView(41, detachedImgB)
    let detachedBtnB = session.views.removeValue(forKey: 40)!
    session.resetRecycledMaterialView(40, detachedBtnB)
    check(!detachedImgB.isHidden, "recycle order B must restore detached child image isHidden = false")
    check((detachedBtnB as? UIButton)?.configuration == nil, "recycle order B must clear configuration")

    // ------------------------------------------------------------------
    // 8. detachMaterialHost clears button.configuration AND restores
    //    uncovered hidden child image views while preserving covered ones!
    // ------------------------------------------------------------------
    snap.addNode(50, flags: SceneFlag.pressable)
    snap.addNode(51, parent: 50)
    snap.materials[50] = ExactSceneMaterial(node: 50, button_style: 9)
    snap.imageSources[51] = ExactSceneImageSource(node: 51, kind: 2)
    snap.imageSourceNames[51] = "gear"
    let btnC = UIButton(type: .system)
    let imgC = UIImageView(image: UIImage(systemName: "gear"))
    session.views[50] = btnC
    session.views[51] = imgC
    btnC.addSubview(imgC)
    session.syncMaterialFace(50)
    check(imgC.isHidden && btnC.configuration?.image != nil, "setup for detachMaterialHost")
    session.detachMaterialHost()
    check(btnC.configuration == nil, "detachMaterialHost must clear button.configuration")
    check(!imgC.isHidden, "detachMaterialHost must restore uncovered hidden child image view")
    check(coveredBtn.configuration == nil, "detachMaterialHost must clear covered button.configuration")
    check(coveredImg.isHidden, "detachMaterialHost must keep Chrome-covered child image hidden")

    print("GLASS_BUTTON_SYMBOL_PASSED")
    exit(0)
  }
}
"##;

pub(crate) const GLASS_NO_IMAGES_HARNESS: &str = r#"
import UIKit

enum SceneTable: UInt32 { case material = 1, textcolour = 2 }
enum SceneFlag { static let pressable: UInt32 = 1 << 0; static let disabled: UInt32 = 1 << 1 }
struct ExactSceneNode { var node: UInt32; var flags: UInt32 = 0 }
struct ExactSceneMaterial {
  var node: UInt32; var material: UInt32 = 0; var group: UInt32 = 0; var group_spacing: Float = 0
  var interactive: UInt32 = 0; var tinted: UInt32 = 0; var tint_light: UInt32 = 0
  var tint_dark: UInt32 = 0; var button_style: UInt32 = 0
}
struct ExactSceneTextColour { var light: UInt32; var dark: UInt32 }
final class Snapshot {
  func node(_ id: UInt32) -> ExactSceneNode? { nil }
  func parent(_ id: UInt32) -> Int64 { -1 }
  func children(_ id: UInt32) -> [UInt32] { [] }
  func subtree(_ roots: [UInt32]) -> [UInt32] { roots }
  func text(_ id: UInt32) -> String { "" }
  func row<T>(_ id: UInt32, _ table: SceneTable) -> T? { nil }
}
final class SessionView: UIView {
  var snapshot: Snapshot? = Snapshot()
  var views: [UInt32: UIView] = [:]
  var layers: [UInt32: CALayer] = [:]
  func mount(_ id: UInt32, ordering: Bool, framing: Bool) {}
}
@main
@MainActor
struct GlassNoImagesMain {
  static func main() {
    let session = SessionView()
    session.detachMaterialHost()
  }
}
"#;
