/** @typedef {'tac' | 'yon'} Realm */
/** @typedef {{ name: string, tac: string[], yon: string[], code: number }} AnnotationRule */
/** @typedef {{ tac?: string, yon?: string, code?: string }} ReachSettings */
/** @typedef {{ realmLanguages: Record<Realm, string[]>, browserHeld: string[], rules: AnnotationRule[] }} RuleTable */

export class RuleTableParser {
  static listConstant = /const (\w+): &(?:'static )?\[&(?:'static )?str\]\s*=\s*&\[([^\]]*)\]/g
  static listAlias = /const (\w+): &'static \[&'static str\]\s*=\s*(?:Self::)?(\w+);/g
  static quoted = /"([^"]*)"/g
  static ruleList = /const \w+: &'static \[Rule\] = &\[([\s\S]*?)(?:\n {4}\]|\)\]);/g
  static ruleStart = /Rule::(?=\w+\()/
  static ruleMaker = /^(\w+)\(/
  static presetMaker = /const fn (\w+)\(name: [^)]*\) -> Self \{\s*Self::new\([^)]*\)\.(\w+)\(\)/g
  static retiredRule = 'retired('
  static builderCall = /\.(\w+)\(([^()]*)\)/g
  static presetBuilder = /const fn (\w+)\(self\) -> Self \{\s*Self \{([\s\S]*?)\.\.self/g
  static presetTac = /tac: (?:AnnotationRules::)?(\w+)/
  static presetYon = /yon: (?:AnnotationRules::)?(\w+)/
  static presetCode = /code: (\d+)/
  static reachArguments = /(?:Self::)?(\w+),\s*(?:Self::)?(\w+)/
  static reachBuilder = 'reach'
  static codeBuilder = 'code'
  static realmLists = { tac: 'TAC', yon: 'YON' }
  static browserHeldList = 'CLIENT_STREAM'
  static startingReach = { tac: 'CLIENT_BEHAVIOR', yon: 'SERVER_BEHAVIOR', code: '1308' }
  static retiredReach = { tac: 'NOWHERE', yon: 'NOWHERE', code: '1308' }

  /**
   * @param {string} source
   * @returns {RuleTable}
   */
  static parse(source) {
    const lists = RuleTableParser.listConstants(source)
    const presets = RuleTableParser.presets(source)
    const realmLanguages = {
      tac: RuleTableParser.listNamed(lists, RuleTableParser.realmLists.tac),
      yon: RuleTableParser.listNamed(lists, RuleTableParser.realmLists.yon),
    }
    const browserHeld = RuleTableParser.listNamed(lists, RuleTableParser.browserHeldList)
    const rules = RuleTableParser.ruleTexts(source).map(text => RuleTableParser.ruleFrom(text, lists, presets))
    return { realmLanguages, browserHeld, rules }
  }

  /**
   * @param {string} source
   * @returns {Map<string, string[]>}
   */
  static listConstants(source) {
    const lists = new Map()
    for (const match of source.matchAll(RuleTableParser.listConstant)) lists.set(match[1], RuleTableParser.quotedWords(match[2]))
    const aliases = new Map([...source.matchAll(RuleTableParser.listAlias)].map(match => [match[1], match[2]]))
    for (const name of aliases.keys()) lists.set(name, RuleTableParser.aliasedList(name, lists, aliases))
    return lists
  }

  /**
   * @param {string} name
   * @param {Map<string, string[]>} lists
   * @param {Map<string, string>} aliases
   * @returns {string[]}
   */
  static aliasedList(name, lists, aliases) {
    const target = aliases.get(name)
    if (target === undefined) return RuleTableParser.listNamed(lists, name)
    return RuleTableParser.aliasedList(target, lists, aliases)
  }

  /**
   * @param {string} source
   * @returns {Map<string, ReachSettings>}
   */
  static presets(source) {
    const presets = new Map()
    for (const match of source.matchAll(RuleTableParser.presetBuilder)) presets.set(match[1], RuleTableParser.presetSettings(match[2]))
    for (const match of source.matchAll(RuleTableParser.presetMaker)) presets.set(match[1], presets.get(match[2]) ?? {})
    return presets
  }

  /**
   * @param {string} body
   * @returns {ReachSettings}
   */
  static presetSettings(body) {
    const settings = {
      tac: body.match(RuleTableParser.presetTac)?.[1],
      yon: body.match(RuleTableParser.presetYon)?.[1],
      code: body.match(RuleTableParser.presetCode)?.[1],
    }
    return Object.fromEntries(Object.entries(settings).filter(([, value]) => value !== undefined))
  }

  /**
   * @param {string} text
   * @returns {string[]}
   */
  static quotedWords(text) {
    return [...text.matchAll(RuleTableParser.quoted)].map(match => match[1])
  }

  /**
   * @param {Map<string, string[]>} lists
   * @param {string} name
   * @returns {string[]}
   */
  static listNamed(lists, name) {
    const list = lists.get(name)
    if (!list) throw new Error(`the annotation rule table has no language list named ${name}`)
    return list
  }

  /**
   * @param {string} source
   * @returns {string[]}
   */
  static ruleTexts(source) {
    const lists = [...source.matchAll(RuleTableParser.ruleList)].map(match => match[1])
    if (lists.length === 0) throw new Error('the annotation rule table has no rule list')
    return lists.flatMap(list => list.split(RuleTableParser.ruleStart).slice(1))
  }

  /**
   * @param {string} text
   * @param {Map<string, string[]>} lists
   * @param {Map<string, ReachSettings>} presets
   * @returns {AnnotationRule}
   */
  static ruleFrom(text, lists, presets) {
    const reach = RuleTableParser.reachSettings(text, presets)
    return {
      name: RuleTableParser.quotedWords(text)[0],
      tac: RuleTableParser.listNamed(lists, String(reach.tac)),
      yon: RuleTableParser.listNamed(lists, String(reach.yon)),
      code: Number(reach.code),
    }
  }

  /**
   * @param {string} text
   * @param {Map<string, ReachSettings>} presets
   * @returns {ReachSettings}
   */
  static reachSettings(text, presets) {
    const retired = text.startsWith(RuleTableParser.retiredRule)
    const maker = String(text.match(RuleTableParser.ruleMaker)?.[1])
    const reach = { ...(retired ? RuleTableParser.retiredReach : RuleTableParser.startingReach), ...presets.get(maker) }
    for (const call of text.matchAll(RuleTableParser.builderCall)) Object.assign(reach, RuleTableParser.callSettings(call, presets))
    return reach
  }

  /**
   * @param {RegExpMatchArray} call
   * @param {Map<string, ReachSettings>} presets
   * @returns {ReachSettings}
   */
  static callSettings(call, presets) {
    const [, name, argumentText] = call
    if (name === RuleTableParser.reachBuilder) return RuleTableParser.reachOf(argumentText)
    if (name === RuleTableParser.codeBuilder) return { code: argumentText.trim() }
    return presets.get(name) ?? {}
  }

  /**
   * @param {string} argumentText
   * @returns {ReachSettings}
   */
  static reachOf(argumentText) {
    const match = argumentText.match(RuleTableParser.reachArguments)
    if (!match) throw new Error(`the annotation rule table has a reach call that names no lists: ${argumentText}`)
    return { tac: match[1], yon: match[2] }
  }
}
